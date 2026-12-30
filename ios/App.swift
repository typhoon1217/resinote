// The app's life: the worker runs while the app is open, and now and then when iOS wakes it.
import BackgroundTasks
import SwiftUI
import UserNotifications

private let passName = "com.typhoonplay.resinote.pass"

@main
struct ResinoteApp: App {
    @UIApplicationDelegateAdaptor(Delegate.self) private var delegate
    @Environment(\.scenePhase) private var phase
    @StateObject private var model = Model()

    var body: some Scene {
        WindowGroup { Screen(model: model) }
            .onChange(of: phase) { phase in
                switch phase {
                case .active: model.start()
                case .background:
                    model.stop()
                    Delegate.ask()
                default: break
                }
            }
    }
}

final class Delegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    func application(_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        BGTaskScheduler.shared.register(forTaskWithIdentifier: passName, using: nil) { task in
            Self.ask()
            let phone = Phone()
            task.expirationHandler = { phone.stop() }
            // iOS gives about half a minute
            if Login.exists { phone.work(seconds: 20) }
            task.setTaskCompleted(success: true)
        }
        return true
    }

    /// iOS decides when; often it is much later
    static func ask() {
        let request = BGAppRefreshTaskRequest(identifier: passName)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }

    /// Also while the app is open
    func userNotificationCenter(_: UNUserNotificationCenter, willPresent _: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .list, .sound]
    }
}

/// Shows state.json and writes config.json; the Rust worker does the rest
@MainActor
final class Model: ObservableObject {
    @Published private(set) var all: All?
    @Published var said: String?
    private var phone: Phone?
    private var timer: Timer?

    #if targetEnvironment(simulator)
    /// To look at the screen with files made for that, see ci/ios-look.sh
    private let still = ProcessInfo.processInfo.environment["RESINOTE_STILL"] != nil
    #else
    private let still = false
    #endif

    func start() {
        reload()
        guard phone == nil, !still else { return }
        timer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.reload() }
        }
        let phone = Phone()
        self.phone = phone
        // some seconds after the app is left, to finish what is being asked
        var grace = UIBackgroundTaskIdentifier.invalid
        grace = UIApplication.shared.beginBackgroundTask {
            phone.stop()
            UIApplication.shared.endBackgroundTask(grace)
            grace = .invalid
        }
        Thread.detachNewThread {
            phone.work()
            DispatchQueue.main.async {
                if grace != .invalid { UIApplication.shared.endBackgroundTask(grace) }
                grace = .invalid
            }
        }
        if Login.exists { askToNotify() }
    }

    func stop() {
        phone?.stop()
        phone = nil
        timer?.invalidate()
        timer = nil
    }

    func reload() { all = All.read() }

    func change(_ edit: (inout Object) -> Void) {
        Store.change(edit)
        reload()
    }

    /// The settings of the account shown
    func set(_ edit: (inout Object) -> Void) {
        Store.change(all?.role?.uid, edit)
        reload()
    }

    func refresh() {
        Store.raise("refresh")
        reload()
    }

    func keep(_ login: String?) {
        if Login.save(login) {
            Store.raise("login")
            if login != nil { askToNotify() }
        } else {
            said = tr("The login could not be stored in the keychain.", "로그인 정보를 키체인에 저장하지 못했습니다.")
        }
        reload()
    }

    func paste() {
        if let found = Login.find(in: UIPasteboard.general.string ?? "", whole: false) {
            keep(found)
        } else {
            said = tr("There is no HoYoLAB login in the clipboard.", "클립보드에 HoYoLAB 로그인 정보가 없습니다.")
        }
    }

    private func askToNotify() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }
}
