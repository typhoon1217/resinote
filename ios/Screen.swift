// The three pages, as in android/…/Screen.kt.
import SwiftUI

extension Color {
    private static func both(_ day: UInt32, _ night: UInt32) -> Color {
        Color(UIColor { $0.userInterfaceStyle == .dark ? UIColor(night) : UIColor(day) })
    }

    static let back = both(0xF1F3F9, 0x11131A)
    static let card = both(0xFFFFFF, 0x1A1D27)
    static let line = both(0xDCE1EB, 0x282D3B)
    static let soft = both(0x5A6276, 0xA3AABD)
    static let bright = both(0x171A22, 0xEEF0F6)
    static let sky = both(0x1C64C4, 0x6CB2FF)
    static let jade = both(0x18794F, 0x5FD0A2)
    static let gold = both(0x8F5B00, 0xEEC06A)
    static let rose = both(0xB93434, 0xF28585)
    static let violet = both(0x6D49C9, 0xB79CF5)
}

private extension UIColor {
    convenience init(_ rgb: UInt32) {
        let part = { (shift: UInt32) in CGFloat(rgb >> shift & 0xFF) / 255 }
        self.init(red: part(16), green: part(8), blue: part(0), alpha: 1)
    }
}

private extension Verdict.Tone {
    var color: Color {
        switch self {
        case .good: return .jade
        case .soft: return .soft
        case .bad: return .rose
        case .soon: return .gold
        case .new: return .sky
        }
    }
}

// ---- pieces ----

struct Small: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
        Text(text).font(.footnote).foregroundColor(.soft).fixedSize(horizontal: false, vertical: true)
    }
}

private struct CardLook: ViewModifier {
    var edge: Color = .line
    func body(content: Content) -> some View {
        content.background(Color.card).clipShape(RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(edge))
    }
}

private extension View {
    func card(_ edge: Color = .line) -> some View { modifier(CardLook(edge: edge)) }
    func wide() -> some View { frame(maxWidth: .infinity, alignment: .leading) }
}

private struct Bar: View {
    let part: Double
    let color: Color
    var high: CGFloat = 6
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(Color.line)
                Capsule().fill(color).frame(width: g.size.width * min(max(part, 0), 1))
            }
        }
        .frame(height: high)
        .accessibilityHidden(true)
    }
}

private struct Warning: View {
    let text: String
    var body: some View {
        Text(text).foregroundColor(.rose).wide().padding(16)
            .background(Color.rose.opacity(0.14)).clipShape(RoundedRectangle(cornerRadius: 16))
    }
}

private struct Press: View {
    let text: String
    var main = false
    let act: () -> Void
    var body: some View {
        Button(action: act) {
            Text(text).fontWeight(.semibold).foregroundColor(main ? .back : .bright)
                .padding(.horizontal, 16).padding(.vertical, 12)
                .background(main ? Color.sky : Color.line).clipShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
    }
}

private struct Choice<T: Hashable>: View {
    let now: T
    let all: [(T, String)]
    let pick: (T) -> Void
    var body: some View {
        Picker("", selection: Binding(get: { now }, set: pick)) {
            ForEach(all, id: \.0) { Text($0.1).tag($0.0) }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
    }
}

private struct Heading: View {
    let text: String
    var note = ""
    var body: some View {
        HStack {
            Text(text).fontWeight(.semibold).accessibilityAddTraits(.isHeader)
            Spacer()
            Small(note)
        }
        .padding(.top, 10)
    }
}

private struct Switch<Below: View>: View {
    let title: String
    var hint = ""
    let on: Bool
    let set: (Bool) -> Void
    @ViewBuilder let below: () -> Below
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Toggle(isOn: Binding(get: { on }, set: set)) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                    if !hint.isEmpty { Small(hint) }
                }
            }
            .tint(.sky)
            if on { below() }
        }
        .padding(.horizontal, 18).padding(.vertical, 12)
    }
}

// ---- pages ----

struct Screen: View {
    @ObservedObject var model: Model
    @State private var tab = UserDefaults.standard.integer(forKey: "tab") // also -tab 1 when launched, to look at it
    @State private var loggingIn = false
    @AppStorage("look") private var look = 0

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Choice(now: tab, all: [(0, tr("Now", "현황")), (1, tr("Codes", "리딤코드")), (2, tr("Settings", "설정"))]) { tab = $0 }
                Button { model.refresh() } label: {
                    Image(systemName: "arrow.clockwise").foregroundColor(.soft).frame(width: 44, height: 44)
                }
                .accessibilityLabel(tr("Refresh", "새로고침"))
            }
            .padding(.horizontal, 16).padding(.vertical, 6)
            if let all = model.all {
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        if all.state.roles.count > 1 { Accounts(all: all, model: model) }
                        switch tab {
                        case 0: NowPage(all: all, model: model, loggingIn: $loggingIn) { tab = 1 }
                        case 1: CodesPage(all: all, model: model, loggingIn: $loggingIn)
                        default: SettingsPage(all: all, model: model, look: $look)
                        }
                    }
                    .padding(.horizontal, 16).padding(.bottom, 24)
                    .frame(maxWidth: 640).frame(maxWidth: .infinity)
                }
                .id(tab) // each page starts at its top
            } else {
                Spacer()
                Small(tr("The settings cannot be read.", "설정 파일을 읽을 수 없습니다."))
                Spacer()
            }
        }
        .foregroundColor(.bright)
        .background(Color.back.ignoresSafeArea())
        .preferredColorScheme(look == 1 ? .light : look == 2 ? .dark : nil)
        .sheet(isPresented: $loggingIn) {
            LoginPage { login in
                loggingIn = false
                if let login { model.keep(login) }
            }
        }
        .alert(model.said ?? "", isPresented: Binding(get: { model.said != nil }, set: { if !$0 { model.said = nil } })) {
            Button(tr("OK", "확인")) {}
        }
    }
}

private struct Accounts: View {
    let all: All
    let model: Model
    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(all.state.roles, id: \.uid) { r in
                    let on = r.uid == all.role?.uid
                    Button { model.change { $0["uid"] = r.uid } } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(r.nickname).fontWeight(.semibold)
                            Small("\(r.server) · Lv.\(r.level)")
                        }
                        .padding(.horizontal, 16).padding(.vertical, 10)
                        .background(Color.sky.opacity(on ? 0.12 : 0))
                        .card(on ? .sky : .line)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
    }
}

private struct LoginCard: View {
    let model: Model
    @Binding var loggingIn: Bool
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(tr("Connect HoYoLAB", "HoYoLAB 연결")).font(.title3).fontWeight(.semibold)
            Text(tr(
                "Log in on HoYoLAB's page, or paste the login copied from the PC app.",
                "HoYoLAB 페이지에서 로그인하거나, PC 앱에서 복사한 로그인 정보를 붙여넣으세요."
            ))
            Small(tr(
                "The login is stored in this device's keychain and sent to HoYoverse only.",
                "로그인 정보는 이 기기의 키체인에 저장하고 호요버스에만 전송합니다."
            ))
            HStack(spacing: 8) {
                Press(text: tr("Log in", "로그인"), main: true) { loggingIn = true }
                Press(text: tr("Paste", "붙여넣기")) { model.paste() }
            }
        }
        .wide().padding(20).card()
    }
}

private struct Tile<Foot: View>: View {
    let title, value, hint: String
    let ready: Bool
    @ViewBuilder let foot: () -> Foot
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Small(title)
            Text(value).font(.title3).fontWeight(.semibold).foregroundColor(ready ? .gold : .bright)
            Small(hint)
            Spacer(minLength: 0)
            foot().padding(.top, 6)
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .card(ready ? Color.gold.opacity(0.4) : .line)
    }
}

private struct NowPage: View {
    let all: All
    let model: Model
    @Binding var loggingIn: Bool
    let codes: () -> Void

    var body: some View {
        let s = all.state
        // of the login, or else of this account
        let problem = s.notesProblem ?? all.account?.notesProblem
        if let problem { Warning(text: problem) }
        if s.login != "good" { LoginCard(model: model, loggingIn: $loggingIn) }
        if let n = all.account?.notes {
            if all.prefs.resin.on { resin(n) }
            let tiles = self.tiles(n)
            ForEach(Array(stride(from: 0, to: tiles.count, by: 2)), id: \.self) { i in
                HStack(spacing: 12) {
                    tiles[i]
                    if i + 1 < tiles.count { tiles[i + 1] }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            let minutes = (now() - n.at) / 60
            Small(minutes < 1 ? tr("Updated just now", "방금 갱신") : tr("Updated {} min ago", "{}분 전 갱신").replacingOccurrences(of: "{}", with: "\(minutes)"))
        } else if s.login == "good", problem == nil {
            Small(tr("Reading from HoYoLAB…", "HoYoLAB에서 읽는 중…")).wide().padding(20).card()
        }
        let waiting = all.judged.filter { $0.verdict.group == .waiting }.count
        Button(action: codes) {
            HStack {
                Text(tr("Promo codes", "리딤코드")).fontWeight(.semibold)
                Spacer()
                Small(
                    (!all.prefs.codes.on ? tr("Off", "자동 신청 꺼짐")
                        : waiting > 0 ? tr("{} waiting", "{}개 신청 대기").replacingOccurrences(of: "{}", with: "\(waiting)") : tr("Nothing new", "새 코드 없음")) + "  ›"
                )
            }
            .padding(18).card()
        }
        .buttonStyle(.plain)
    }

    private func resin(_ n: Notes) -> some View {
        let resin = n.resinNow
        let gold = resin >= min(all.prefs.resinAt, n.resinMax)
        return VStack(alignment: .leading, spacing: 12) {
            Small(tr("Original Resin", "오리지널 레진"))
            HStack(alignment: .lastTextBaseline) {
                Text("\(resin)").font(.system(size: 46, weight: .semibold)).foregroundColor(gold ? .gold : .bright)
                Text("/ \(n.resinMax)").foregroundColor(.soft)
                Spacer()
                if resin >= n.resinMax {
                    Text(tr("Full", "가득 찼습니다")).fontWeight(.semibold).foregroundColor(.gold)
                } else {
                    VStack(alignment: .trailing, spacing: 2) {
                        Text(until(n.resinFullAt)).fontWeight(.semibold)
                        Small(clock(n.resinFullAt) + tr(" full", " 가득 참"))
                    }
                }
            }
            Bar(part: Double(resin) / Double(max(n.resinMax, 1)), color: gold ? .gold : .sky, high: 10)
        }
        .padding(20).card()
    }

    private func tiles(_ n: Notes) -> [AnyView] {
        let t = now()
        var tiles: [AnyView] = []
        if all.prefs.realm.on {
            let full = n.realmMax > 0 && t >= n.realmFullAt
            let coins = full ? n.realmMax : n.realm
            tiles.append(AnyView(Tile(
                title: tr("Realm Currency", "선계 주화"), value: "\(coins) / \(n.realmMax)",
                hint: full ? tr("Full", "가득 참 · 수령하세요") : until(n.realmFullAt) + tr(" until full", " 후 가득 참"), ready: full
            ) { Bar(part: Double(coins) / Double(max(n.realmMax, 1)), color: full ? .gold : .jade) }))
        }
        if all.prefs.expeditions.on {
            let times = n.expeditions
            let done = times.filter { $0 <= t }.count
            let last = times.filter { $0 > t }.max()
            let hint = last.map { until($0) + tr(" until all are back", " 후 모두 완료") }
                ?? (times.isEmpty ? tr("Nobody is out", "보낸 캐릭터가 없습니다") : tr("All are back", "모두 완료 · 수령하세요"))
            tiles.append(AnyView(Tile(
                title: tr("Expeditions", "탐사 파견"), value: "\(done) / \(times.count) " + tr("back", "완료"), hint: hint, ready: last == nil
            ) {
                HStack(spacing: 4) {
                    ForEach(0 ..< max(n.expeditionsMax, times.count), id: \.self) {
                        Capsule().fill($0 < done ? Color.gold : $0 < times.count ? .violet : .line).frame(height: 6)
                    }
                }
                .accessibilityHidden(true)
            }))
        }
        if all.prefs.transformer.on {
            let name = tr("Parametric Transformer", "매개변수 물질 변환기")
            if let at = n.transformerAt {
                let ready = at <= t
                tiles.append(AnyView(Tile(
                    title: name, value: ready ? tr("Ready", "사용 가능") : until(at),
                    hint: ready ? tr("Can be used now", "지금 쓸 수 있습니다") : clock(at) + tr(" ready", " 사용 가능"), ready: ready
                ) { Bar(part: 1 - Double(at - t) / (7 * 86400), color: ready ? .gold : .violet) }))
            } else {
                tiles.append(AnyView(Tile(
                    title: name, value: tr("Not obtained", "없음"), hint: tr("This account has none", "이 계정에는 없습니다"), ready: false
                ) { EmptyView() }))
            }
        }
        let all = n.tasks >= n.tasksMax
        tiles.append(AnyView(Tile(
            title: tr("Daily Commissions", "일일 의뢰"), value: "\(n.tasks) / \(n.tasksMax)",
            hint: n.tasksClaimed ? tr("Reward claimed", "추가 보상까지 받음")
                : all ? tr("Reward at Katheryne's", "캐서린에게 추가 보상을 받으세요") : tr("Not finished today", "오늘 의뢰가 남았습니다"),
            ready: !n.tasksClaimed && all
        ) { EmptyView() }))
        tiles.append(AnyView(Tile(
            title: tr("Weekly Bosses", "주간 보스"), value: "\(n.bossesLeft) / \(n.bossesMax)",
            hint: tr("half-price claims left", "반값 횟수 남음"), ready: false
        ) { EmptyView() }))
        return tiles
    }
}

private struct CodesPage: View {
    let all: All
    let model: Model
    @Binding var loggingIn: Bool
    @State private var copied: String?

    var body: some View {
        let s = all.state
        if let problem = s.redeemProblem ?? all.account?.redeemProblem { Warning(text: problem) }
        if let problem = s.offersProblem {
            Warning(text: tr("The code lists cannot be read: ", "코드 목록을 읽지 못했습니다: ") + problem)
        }
        if s.login != "good" || s.redeemLogin != "good" { LoginCard(model: model, loggingIn: $loggingIn) }
        HStack {
            Small(
                !all.prefs.codes.on ? tr("Automatic redemption is off", "자동 신청이 꺼져 있습니다")
                    : s.offersAt == 0 ? tr("Looking for codes…", "코드를 찾는 중…")
                    : tr("Last looked ", "마지막 확인 ") + clock(s.offersAt) + "\n" + tr("Tap a code to copy it", "코드를 누르면 복사됩니다")
            )
            Spacer()
            Press(text: tr("Redeem page", "공식 교환 페이지")) {
                UIApplication.shared.open(URL(string: "https://genshin.hoyoverse.com/gift")!)
            }
        }
        let judged = all.judged
        ForEach(Verdict.Group.allCases, id: \.self) { group in
            let these = judged.filter { $0.verdict.group == group }
            if !these.isEmpty {
                Heading(text: title(group), note: "\(these.count)")
                VStack(spacing: 0) {
                    ForEach(Array(these.enumerated()), id: \.offset) { i, one in
                        if i > 0 { Divider() }
                        row(one.offer, one.verdict)
                    }
                }
                .card()
            }
        }
    }

    private func title(_ group: Verdict.Group) -> String {
        switch group {
        case .waiting: return tr("To redeem", "신청할 코드")
        case .done: return tr("Done", "처리된 코드")
        case .unusable: return tr("Not usable", "쓸 수 없는 코드")
        }
    }

    private func row(_ offer: Offer, _ v: Verdict) -> some View {
        let code = offer.codes.first ?? ""
        let rewards = offer.rewards.split(separator: ";").map(String.init).filter { !$0.allSatisfy(\.isWhitespace) }.map(reward)
        return Button {
            UIPasteboard.general.string = code
            copied = code
        } label: {
            VStack(alignment: .leading, spacing: 3) {
                HStack {
                    Text(code + (offer.codes.count > 1 ? "  +\(offer.codes.count - 1)" : "")).fontWeight(.semibold)
                    Spacer()
                    Text(copied == code ? tr("Copied", "복사했습니다") : v.label).foregroundColor(v.tone.color)
                }
                if !rewards.isEmpty { Small(rewards.joined(separator: "  ·  ")) }
                if !v.why.isEmpty { Small(v.why).frame(maxWidth: .infinity, alignment: .trailing) }
            }
            .padding(.horizontal, 18).padding(.vertical, 12)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

private struct SettingsPage: View {
    let all: All
    let model: Model
    @Binding var look: Int

    var body: some View {
        let c = all.prefs
        Group {
            Heading(text: tr("Automatic", "자동 실행"))
            watch("codes", c.codes, tr("Redeem new codes", "새 리딤코드 자동 신청"), tr("Looks for codes and redeems them", "새 코드를 찾아 바로 신청합니다"))
                .card()
            Heading(text: tr("What to watch", "확인할 항목"))
            VStack(spacing: 0) {
                watch("resin", c.resin, tr("Original Resin", "오리지널 레진"))
                Divider()
                watch("realm", c.realm, tr("Realm Currency", "선계 주화"))
                Divider()
                watch("expeditions", c.expeditions, tr("Expeditions", "탐사 파견"))
                Divider()
                watch("transformer", c.transformer, tr("Parametric Transformer", "매개변수 물질 변환기"))
            }
            .card()
            Small(tr(
                "Switched off means hidden and no notification. HoYoLAB sends these four together, so all are updated when one is due. While the app is closed, iOS decides when it may look: often hours apart, and not at all after you swipe the app away. Open it now and then.",
                "끄면 현황과 알림에서 빠집니다. HoYoLAB이 네 항목을 한꺼번에 보내 주므로 하나를 확인할 때 함께 갱신됩니다. 앱을 닫아 두면 언제 확인할지는 iOS가 정합니다. 몇 시간씩 걸릴 수 있고, 앱을 위로 밀어 종료하면 확인하지 않습니다. 가끔 앱을 열어 주세요."
            ))
        }
        Group {
            Heading(text: tr("Notifications", "알림"))
            Switch(title: tr("Show notifications", "알림 받기"), on: c.notify, set: { on in model.set { $0["notify"] = on } }) {
                Small(tr("When resin reaches", "레진이 이만큼 차면"))
                Choice(now: c.resinAt, all: Set([120, 160, 180, 200, c.resinAt]).sorted().map { ($0, "\($0)") }) { at in
                    model.set { $0["resin_at"] = at }
                }
            }
            .card()
            Heading(text: tr("Look", "화면"))
            Choice(now: look, all: [(0, tr("Automatic", "자동")), (1, tr("Light", "라이트")), (2, tr("Dark", "다크"))]) { look = $0 }
                .padding(18).card()
        }
        Group {
            let s = all.state
            Heading(text: tr("HoYoLAB account", "HoYoLAB 계정"), note: s.roles.count > 1 ? tr("the same for all accounts", "모든 계정에 공통") : "")
            Switch(
                title: tr("Daily check-in", "HoYoLAB 자동 출석"),
                hint: s.checkInProblem ?? s.checkedIn.map { tr("Last: ", "마지막 출석: ") + $0 } ?? tr("Once a day", "하루 한 번"),
                on: all.config.autoCheckIn, set: { on in model.change { $0["auto_check_in"] = on } }
            ) { EmptyView() }
                .card()
            if s.login != "missing" {
                HStack {
                    Small(s.roles.map { "\($0.nickname) · UID \($0.uid)" }.joined(separator: "\n"))
                    Spacer()
                    Press(text: tr("Log out", "로그아웃")) { model.keep(nil) }
                }
                .padding(18).card()
            }
            Small(tr("Unofficial fan-made tool, not affiliated with HoYoverse.", "비공식 팬 제작 도구이며 HoYoverse와 관련이 없습니다."))
        }
    }

    private func watch(_ key: String, _ w: Watch, _ title: String, _ hint: String = "") -> some View {
        func edit(_ field: String, _ value: Any) {
            model.set {
                var one = $0[key] as? Object ?? [:]
                one[field] = value
                $0[key] = one
            }
        }
        let label = { (m: Int) in m % 60 == 0 ? "\(m / 60)" + tr(" h", "시간") : "\(m)" + tr(" min", "분") }
        return Switch(title: title, hint: hint, on: w.on, set: { edit("on", $0) }) {
            Choice(now: w.every, all: Set([10, 30, 60, 180, w.every]).sorted().map { ($0, label($0)) }) { edit("every", $0) }
        }
    }
}
