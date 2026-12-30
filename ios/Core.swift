// What crates/ios offers, and what it asks for while it works.
import Foundation
import Security
import UserNotifications

let locale = Locale.preferredLanguages.first ?? "en"
private let korean = locale.hasPrefix("ko")
/// The other languages, by the English text; see crates/core/src/lang.rs
private let words: [String: String] = take(resinote_words(locale))
    .flatMap { try? JSONDecoder().decode([String: String].self, from: Data($0.utf8)) } ?? [:]

func tr(_ en: String, _ ko: String) -> String { korean ? ko : words["\(en)#\(ko)"] ?? words[en] ?? en }

/// Handed to Rust for one run of the worker
final class Phone {
    private let lock = NSLock()
    private var on = true

    func stop() {
        lock.lock()
        on = false
        lock.unlock()
    }

    fileprivate var going: Bool {
        lock.lock()
        defer { lock.unlock() }
        return on
    }

    /// Blocks until stopped, or with `seconds` until what is due is done
    func work(seconds: UInt32 = 0) {
        let me = Unmanaged.passRetained(self)
        defer { me.release() }
        var host = ResinoteHost(
            context: me.toOpaque(),
            cookies: { _, found in
                switch Login.read() {
                case .success(let text?):
                    found?.pointee = strdup(text)
                    return 1
                case .success(nil): return 0
                case .failure: return -1
                }
            },
            notify: { _, title, body in
                guard let title, let body else { return }
                let note = UNMutableNotificationContent()
                note.title = String(cString: title)
                note.body = String(cString: body)
                note.sound = .default
                // the same title again replaces the older one
                UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: note.title, content: note, trigger: nil))
            },
            go: { context in
                guard let context else { return false }
                return Unmanaged<Phone>.fromOpaque(context).takeUnretainedValue().going
            },
            locale: nil
        )
        locale.withCString {
            host.locale = $0
            resinote_work(Store.dir, &host, seconds)
        }
    }
}

/// The login, in the keychain of this device only
enum Login {
    struct Unreadable: Error {}

    private static let item: [CFString: Any] = [
        kSecClass: kSecClassGenericPassword, kSecAttrService: "resinote", kSecAttrAccount: "hoyolab",
    ]

    static func read() -> Result<String?, Unreadable> {
        var query = item
        query[kSecReturnData] = true
        var found: CFTypeRef?
        switch SecItemCopyMatching(query as CFDictionary, &found) {
        case errSecSuccess: return .success((found as? Data).flatMap { String(data: $0, encoding: .utf8) })
        case errSecItemNotFound: return .success(nil)
        default: return .failure(Unreadable())
        }
    }

    static var exists: Bool {
        if case .success(.some) = read() { return true }
        return false
    }

    /// nil forgets it
    static func save(_ text: String?) -> Bool {
        let gone = SecItemDelete(item as CFDictionary)
        guard let text else { return gone == errSecSuccess || gone == errSecItemNotFound }
        var new = item
        new[kSecValueData] = Data(text.utf8)
        // also readable for the work in the background, but in no backup
        new[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        return SecItemAdd(new as CFDictionary, nil) == errSecSuccess
    }

    /// The login in what was pasted or what the page set
    static func find(in text: String, whole: Bool) -> String? { take(resinote_login(text, whole)) }
}

private func take(_ s: UnsafeMutablePointer<CChar>?) -> String? {
    guard let s else { return nil }
    defer { resinote_free(s) }
    return String(cString: s)
}

typealias Object = [String: Any]

enum Store {
    static let dir: String = {
        var url = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("resinote")
        let new = !FileManager.default.fileExists(atPath: url.path)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? url.setResourceValues(values)
        // the keychain outlives an app that was deleted; whoever installs it anew starts without a login
        if new { _ = Login.save(nil) }
        return url.path
    }()

    static func read() -> Data? { take(resinote_read(dir)).map { Data($0.utf8) } }

    static func change(_ edit: (inout Object) -> Void) {
        guard let data = read(), let all = try? JSONSerialization.jsonObject(with: data) as? Object,
              var config = all["config"] as? Object else { return }
        edit(&config)
        guard let new = try? JSONSerialization.data(withJSONObject: config) else { return }
        _ = resinote_write(dir, String(decoding: new, as: UTF8.self))
    }

    /// Changes the settings of one account, which start as a copy of the common ones; Rust drops
    /// what does not belong there
    static func change(_ uid: String?, _ edit: (inout Object) -> Void) {
        change { config in
            guard let uid else { return edit(&config) }
            var accounts = config["accounts"] as? Object ?? [:]
            var mine = accounts[uid] as? Object ?? config.filter { $0.key != "accounts" }
            edit(&mine)
            accounts[uid] = mine
            config["accounts"] = accounts
        }
    }

    /// Tells the worker to look again now ("refresh"), or at another login ("login")
    static func raise(_ key: String) {
        change { $0[key] = ($0[key] as? Int ?? 0) + 1 }
    }
}
