// HoYoLAB's own page; ends as soon as the login cookies are there.
import SwiftUI
import WebKit

struct LoginPage: View {
    let done: (String?) -> Void

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 12) {
                Small(tr(
                    "Log in with e-mail and password. Google does not allow its login inside apps; for a Google account, set a HoYoverse password or paste the login from the PC app.",
                    "이메일과 비밀번호로 로그인하세요. Google은 앱 안에서의 로그인을 막습니다. Google 계정이면 호요버스 비밀번호를 설정하거나, PC 앱에서 로그인 정보를 복사해 붙여넣으세요."
                ))
                Spacer(minLength: 0)
                Button(tr("Cancel", "취소")) { done(nil) }
            }
            .padding(16)
            .background(Color.card)
            Web(found: { done($0) })
        }
        .background(Color.card.ignoresSafeArea())
    }
}

private struct Web: UIViewRepresentable {
    let found: (String) -> Void

    func makeCoordinator() -> Watcher { Watcher(found) }

    func makeUIView(context: Context) -> WKWebView {
        let settings = WKWebViewConfiguration()
        // nothing of it stays: the login is kept in one place only
        settings.websiteDataStore = .nonPersistent()
        let web = WKWebView(frame: .zero, configuration: settings)
        web.allowsBackForwardNavigationGestures = true
        // The home page asks a phone to get the HoYoLAB app first; this one opens the login right away.
        let page = "https://act.hoyolab.com/app/community-game-records-sea/m.html?lang=" + tr("en-us", "ko-kr")
        web.load(URLRequest(url: URL(string: page)!))
        context.coordinator.watch(settings.websiteDataStore.httpCookieStore)
        return web
    }

    func updateUIView(_: WKWebView, context _: Context) {}

    static func dismantleUIView(_ web: WKWebView, coordinator: Watcher) {
        coordinator.end()
        web.stopLoading()
    }

    final class Watcher {
        private var found: ((String) -> Void)?
        private var timer: Timer?

        init(_ found: @escaping (String) -> Void) { self.found = found }

        func watch(_ store: WKHTTPCookieStore) {
            timer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
                store.getAllCookies { self?.look($0) }
            }
        }

        private func look(_ cookies: [HTTPCookie]) {
            let ours = cookies.filter { $0.domain == "hoyolab.com" || $0.domain.hasSuffix(".hoyolab.com") }
            let text = ours.map { "\($0.name)=\($0.value)" }.joined(separator: "; ")
            guard let login = Login.find(in: text, whole: true), let found else { return }
            end()
            found(login)
        }

        func end() {
            timer?.invalidate()
            timer = nil
            found = nil
        }
    }
}
