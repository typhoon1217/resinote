// config.json and state.json as the screen reads them; see crates/core/src/state.rs.
import Foundation

struct All: Decodable {
    let config: Config
    let state: Status

    static func read() -> All? {
        guard let data = Store.read() else { return nil }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try? decoder.decode(All.self, from: data)
    }

    /// The account the user chose, also before the worker has followed, or else the one the worker did
    var role: Role? {
        state.roles.first { $0.uid == config.uid } ?? state.roles.first { $0.uid == state.uid }
    }

    var prefs: Prefs { role.flatMap { config.accounts[$0.uid] } ?? config.base }
    var account: Account? { role.flatMap { state.accounts[$0.uid] } }

    var judged: [(offer: Offer, verdict: Verdict)] {
        let tried = role.flatMap { state.attempts[$0.uid] } ?? [:]
        return state.offers.map { ($0, Verdict($0, tried, role?.region)) }
    }
}

struct Watch: Decodable {
    let on: Bool
    let every: Int
}

struct Prefs: Decodable {
    let codes, resin, realm, expeditions, transformer: Watch
    let notify: Bool
    let resinAt: Int
}

struct Config: Decodable {
    /// At the top level of the file
    let base: Prefs
    let accounts: [String: Prefs]
    let autoCheckIn: Bool
    let uid: String?

    private enum Keys: String, CodingKey { case accounts, autoCheckIn, uid }

    init(from decoder: Decoder) throws {
        base = try Prefs(from: decoder)
        let c = try decoder.container(keyedBy: Keys.self)
        accounts = try c.decode([String: Prefs].self, forKey: .accounts)
        autoCheckIn = try c.decode(Bool.self, forKey: .autoCheckIn)
        uid = try c.decodeIfPresent(String.self, forKey: .uid)
    }
}

struct Role: Decodable {
    let uid, region, nickname: String
    let level: Int

    var server: String {
        switch region {
        case "os_asia": return tr("Asia", "아시아")
        case "os_usa": return tr("America", "아메리카")
        case "os_euro": return tr("Europe", "유럽")
        case "os_cht": return "TW/HK/MO"
        default: return ""
        }
    }
}

struct Notes: Decodable {
    let at, resin, resinMax, resinFullAt, realm, realmMax, realmFullAt: Int
    let tasks, tasksMax, bossesLeft, bossesMax, expeditionsMax: Int
    let tasksClaimed: Bool
    let expeditions: [Int]
    let transformerAt: Int?

    /// One every eight minutes, also since the last reading
    var resinNow: Int {
        if resin >= resinMax { return resin }
        return min(max(resinMax - (max(0, resinFullAt - now()) + 479) / 480, resin), resinMax)
    }
}

struct Account: Decodable {
    let notes: Notes?
    let notesProblem, redeemProblem: String?
}

struct Offer: Decodable {
    let codes: [String]
    let rewards, servers: String
    let until: String?
}

struct Attempt: Decodable {
    let outcome: String
    let at, next: Int
    let message: String
}

struct Status: Decodable {
    /// missing, good or expired
    let login, redeemLogin: String
    let roles: [Role]
    let uid: String?
    let accounts: [String: Account]
    let offers: [Offer]
    let offersAt: Int
    let notesProblem, offersProblem, redeemProblem, checkInProblem, checkedIn: String?
    let attempts: [String: [String: Attempt]]
}

/// Mirrors `judge` in crates/desktop/src/view.rs
struct Verdict {
    enum Group: Int, CaseIterable { case waiting, done, unusable }
    enum Tone { case good, soft, bad, soon, new }

    let group: Group
    let label: String
    let tone: Tone
    let why: String

    private init(_ group: Group, _ label: String, _ tone: Tone, _ why: String = "") {
        (self.group, self.label, self.tone, self.why) = (group, label, tone, why)
    }

    init(_ offer: Offer, _ tried: [String: Attempt], _ region: String?) {
        let attempts = offer.codes.map { tried[$0] }
        func of(_ outcome: String) -> Attempt? { attempts.compactMap { $0 }.first { $0.outcome == outcome } }
        let servers = offer.servers.split { !($0.isASCII && $0.isLetter) }.map(String.init)
        let mine = region.flatMap { ["os_usa": "NA", "os_euro": "EU", "os_asia": "SEA", "os_cht": "SAR"][$0] }
        if let a = of("redeemed") {
            self.init(.done, tr("Redeemed", "신청 완료"), .good, clock(a.at))
        } else if of("already") != nil {
            self.init(.done, tr("Used before", "이미 사용함"), .soft)
        } else if let a = attempts.first ?? nil, attempts.allSatisfy({ $0?.outcome == "refused" }) {
            self.init(.unusable, tr("Not accepted", "신청 불가"), .bad, a.message)
        } else if let mine, !servers.isEmpty, !servers.contains(where: { ["G", "A", mine].contains($0) }) {
            let only = servers == ["CN"] ? tr("China only", "중국 서버 전용") : servers.joined(separator: ", ")
            self.init(.unusable, tr("Other server", "다른 서버용"), .soft, only)
        } else if let last = offer.until, last < today() {
            self.init(.unusable, tr("Expired", "기간 만료"), .soft, last)
        } else if let a = of("later") {
            self.init(.waiting, tr("Trying again", "재시도 예정"), .soon, clock(a.next) + " · " + a.message)
        } else {
            self.init(.waiting, tr("Waiting", "신청 대기"), .new)
        }
    }
}

// ---- values ----

func now() -> Int { Int(Date().timeIntervalSince1970) }

private func written(_ at: Date, _ format: String, _ zone: TimeZone = .current) -> String {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.timeZone = zone
    f.dateFormat = format
    return f.string(from: at)
}

private func today() -> String { written(Date(), "yyyy-MM-dd", TimeZone(secondsFromGMT: 0)!) }

func clock(_ at: Int) -> String {
    let time = Date(timeIntervalSince1970: TimeInterval(at))
    if Calendar.current.isDateInToday(time) { return written(time, "HH:mm") }
    if Calendar.current.isDateInTomorrow(time) { return tr("tomorrow", "내일") + " " + written(time, "HH:mm") }
    return written(time, "MM/dd HH:mm")
}

func until(_ at: Int) -> String {
    let minutes = max(0, at - now() + 59) / 60
    let (d, h, m) = (minutes / 1440, minutes / 60 % 24, minutes % 60)
    let (day, hour, min) = (tr(" d", "일"), tr(" h", "시간"), tr(" min", "분"))
    if d > 0 { return h == 0 ? "\(d)\(day)" : "\(d)\(day) \(h)\(hour)" }
    if h > 0 { return m == 0 ? "\(h)\(hour)" : "\(h)\(hour) \(m)\(min)" }
    return "\(m)\(min)"
}

func reward(_ text: String) -> String {
    let parts = text.components(separatedBy: "*")
    let name = (parts.count > 1 ? parts.dropLast().joined(separator: "*") : text)
        .trimmingCharacters(in: CharacterSet(charactersIn: " \""))
    let known = [
        "Primogem": "원석", "Mora": "모라", "Hero's Wit": "대영웅의 경험", "Adventurer's Experience": "모험가의 경험",
        "Mystic Enhancement Ore": "정제용 마법 광물", "Fine Enhancement Ore": "정제용 좋은 광물",
    ]
    let said = tr(name, known[name] ?? name)
    return parts.count > 1 ? "\(said) ×\(parts.last!)" : said
}
