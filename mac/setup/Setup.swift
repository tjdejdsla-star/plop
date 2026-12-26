// plop 앱. 받은 디스크 이미지 속의 plop.app 이 이것이다.
//
// 처음 깔기, 새 판으로 바꾸기, 지우기를 창 하나에서 한다. 화면은 plop 안의 web/welcome 이 맡고, 이 앱은 그 화면이 못 하는 일만 한다.
//   Page.swift    화면 파일 건네기, 이 Mac 의 plop 서버에 대신 묻기
//   Scripts.swift install.command·uninstall.command 돌리기
//   Guide.swift   시스템 설정 옆에 붙는 한 줄 안내
//   Home.swift    다 끝난 뒤. macOS 26 이상에서는 제자리에 plop 의 Mac 앱을 놓고 물러나고, 그보다 낮으면 이 창이 그대로 plop 화면이 된다
// 만들기: mac/build.py
import AppKit
import WebKit

@main
enum Main {
    @MainActor static func main() {
        let setup = Setup()
        NSApplication.shared.delegate = setup
        withExtendedLifetime(setup) { NSApplication.shared.run() }
    }
}

@MainActor
final class Setup: NSObject, NSApplicationDelegate, NSWindowDelegate, WKScriptMessageHandlerWithReply, WKNavigationDelegate, WKUIDelegate {
    static let size = NSSize(width: 460, height: 560)
    /// 화면의 종이색과 같게. 화면이 그려지기 전에 번쩍이지 않는다
    static let paper = NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? NSColor(white: 29 / 255, alpha: 1) : .white }

    let scripts = Scripts()
    let guide = Guide()
    var window: NSWindow?
    var web: WKWebView?
    var home: Home?
    private var mode = "first"
    private var press: NSEvent?
    private var awake: NSObjectProtocol?
    private(set) var ko = Locale.preferredLanguages.first?.hasPrefix("ko") ?? false

    func t(_ korean: String, _ english: String) -> String { ko ? korean : english }

    // MARK: 켜고 끄기

    func applicationDidFinishLaunching(_ note: Notification) {
        menu()
        Task {
            let late = Task {   // 서버가 바로 답하지 않으면 기다리는 동안 물방울을 보여 준다
                try await Task.sleep(nanoseconds: 600_000_000)
                try Task.checkCancellation()
                mode = "wait"
                open()
            }
            mode = await look()
            late.cancel()
            if mode == "home" { await goHome() } else if web == nil { open() } else { web?.evaluateJavaScript("plopStep('ready')", completionHandler: nil) }
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { true }

    func applicationWillTerminate(_ note: Notification) { Place.forget() }

    /// 까는 중에 끄면 스크립트가 앞 판으로 되돌리고 끝날 때까지 기다린다
    func applicationShouldTerminate(_ app: NSApplication) -> NSApplication.TerminateReply {
        guard scripts.busy else { return .terminateNow }
        scripts.stop { NSApp.reply(toApplicationShouldTerminate: true) }
        window?.orderOut(nil)
        return .terminateLater
    }

    /// 무엇을 하러 열었나
    private func look() async -> String {
        if CommandLine.arguments.contains("--remove") { return "remove" }
        guard let now = Installed.find() else { return "first" }
        if Installed.newer(Installed.mine, than: now.version) { return "update" }
        for wait in [0, 1, 1, 2, 3, 4, 4] {   // 막 로그인한 Mac 에서는 서버가 아직 켜지는 중일 수 있다
            try? await Task.sleep(nanoseconds: UInt64(wait) * 1_000_000_000)
            if await Server.call("/health", within: 2).status == 200 {
                let first = await Server.call("/firstrun", within: 5)
                let done = (try? JSONSerialization.jsonObject(with: Data(first.text.utf8)) as? [String: Any])?["done_at"]
                return first.status == 200 && !(done is NSNumber) ? "resume" : "home"
            }
        }
        return "repair"
    }

    // MARK: 창

    private func open() {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.mediaTypesRequiringUserActionForPlayback = []
        config.setURLSchemeHandler(Page(), forURLScheme: Page.scheme)
        config.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "plop")
        if #available(macOS 14, *) { config.preferences.inactiveSchedulingPolicy = .none }   // 시스템 설정에 가려져 있어도 켜진 것을 알아챈다

        let web = WKWebView(frame: NSRect(origin: .zero, size: Self.size), configuration: config)
        web.navigationDelegate = self
        web.uiDelegate = self
        web.setValue(false, forKey: "drawsBackground")
        self.web = web

        let window = NSWindow(contentRect: web.frame, styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.title = "plop"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.backgroundColor = Self.paper
        window.contentView = web
        window.delegate = self
        window.center()
        self.window = window

        awake = ProcessInfo.processInfo.beginActivity(options: .userInitiated, reason: "setup")
        NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] in self?.press = $0; return $0 }
        web.load(URLRequest(url: Page.start))
        Task {   // 화면이 다 그려지면 보인다. 늦어도 1.5초 뒤에는 보인다
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            show()
        }
    }

    private func show() {
        guard let window, !window.isVisible, !window.isMiniaturized else { return }
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(web)
        NSApp.activate(ignoringOtherApps: true)
    }

    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) { show() }

    func webViewWebContentProcessDidTerminate(_ web: WKWebView) { web.load(URLRequest(url: Page.start)) }

    /// 화면 속 바깥 주소는 쓰던 브라우저로
    func webView(_ web: WKWebView, createWebViewWith config: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if let url = action.request.url, ["http", "https"].contains(url.scheme) { NSWorkspace.shared.open(url) }
        return nil
    }

    // MARK: 화면이 부탁하는 일 (web/welcome/welcome.js 의 native)

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) async -> (Any?, String?) {
        guard message.frameInfo.isMainFrame, message.frameInfo.securityOrigin.protocol == Page.scheme,
              let ask = message.body as? [String: Any], let act = ask["act"] as? String else { return (nil, "?") }
        return (await answer(act, ask), nil)
    }

    private func answer(_ act: String, _ ask: [String: Any]) async -> Any? {
        switch act {
        case "env":
            return ["mode": mode, "lang": ko ? "ko" : "en", "version": Installed.mine, "news": Installed.news(ko), "bar": bar()]
        case "lang":
            ko = ask["lang"] as? String == "ko"
            UserDefaults.standard.set([ko ? "ko" : "en"], forKey: "AppleLanguages")   // 다음에 열 때도, 새 판이 앱을 고를 때도(install.command) 고른 말로
            menu()
        case "api":
            let body = ask["body"] as? String
            // 보내는 말은 Mac 암호를 칠 때까지 기다리기도 한다(Chrome 확장을 까는 걸음). 본체가 기다리는 5분보다 조금 길게
            let got = await Server.call(ask["path"] as? String ?? "/", body, within: body == nil ? 20 : 330)
            return ["status": got.status, "text": got.text]
        case "install":
            let app = await Task.detached { Place.local() }.value
            let got = await scripts.run("install.command", from: app, ["PLOP_LANG": ko ? "ko" : "en", "PLOP_NO_OPEN": "1"]) { [weak self] step in
                self?.web?.evaluateJavaScript("plopStep('\(step.filter(\.isLetter))')", completionHandler: nil)
            }
            if got.why == nil { await Task.detached { Place.keep() }.value }
            return ["ok": got.why == nil, "why": got.why ?? "", "log": got.log]
        case "remove":
            let drop = ask["keep"] as? Bool == false ? "1" : "0"
            let got = await scripts.run("uninstall.command", ["PLOP_LANG": ko ? "ko" : "en", "PLOP_DEL_DATA": drop, "PLOP_DEL_KEYS": drop, "PLOP_KEEP_APP": Bundle.main.bundlePath])
            if got.why == nil { mode = "gone" }
            return ["ok": got.why == nil]
        case "guide":
            if ask["pane"] != nil {
                guide.show(.init(ask: t("시스템 설정 열기를 눌러 주세요", "Click Open System Settings"), turn: t("plop 을 켜 주세요", "Turn on plop"),
                                 note: t("Mac 암호를 물으면 넣어 주세요", "Enter your Mac password if asked"), on: t("켜졌어요", "It’s on")), beside: window) { [weak self] in
                    self?.web?.evaluateJavaScript("plopStep('denied')", completionHandler: nil)
                }
            } else if ask["done"] != nil { guide.done() } else { guide.hide() }
        case "front":
            guide.close()
            window?.orderFrontRegardless()
            window?.makeKey()
            NSApp.activate(ignoringOtherApps: true)
        case "drag":
            if let press, NSEvent.pressedMouseButtons & 1 == 1 { window?.performDrag(with: press) }
        case "home":
            await goHome()
        case "quit":
            if mode == "gone", Place.settled(Bundle.main.bundleURL) { try? FileManager.default.trashItem(at: Bundle.main.bundleURL, resultingItemURL: nil) }
            NSApp.terminate(nil)
        default:
            return nil
        }
        return true
    }

    /// 창 단추 세 개가 차지한 자리. 화면의 맨 윗줄이 그 높이에 맞춘다
    private func bar() -> [String: Double] {
        guard let last = window?.standardWindowButton(.zoomButton), let box = last.superview, let window else { return [:] }
        let at = box.convert(last.frame, to: nil)
        return ["h": Double((window.frame.height - at.midY) * 2), "x": Double(at.maxX)]
    }

    // MARK: 메뉴 막대

    private func menu() {
        let bar = NSMenu()
        func add(_ title: String, _ items: [(String, Selector?, String)]) {
            let menu = NSMenu(title: title), head = NSMenuItem()
            for (name, act, key) in items { menu.addItem(name.isEmpty ? .separator() : NSMenuItem(title: name, action: act, keyEquivalent: key)) }
            head.submenu = menu
            bar.addItem(head)
        }
        add("plop", [(t("plop 에 관하여", "About plop"), #selector(about), ""), ("", nil, ""), (t("plop 가리기", "Hide plop"), #selector(NSApplication.hide(_:)), "h"),
                     (t("기타 가리기", "Hide Others"), #selector(NSApplication.hideOtherApplications(_:)), ""), (t("모두 보기", "Show All"), #selector(NSApplication.unhideAllApplications(_:)), ""),
                     ("", nil, ""), (t("plop 종료", "Quit plop"), #selector(NSApplication.terminate(_:)), "q")])
        add(t("편집", "Edit"), [(t("실행 취소", "Undo"), Selector(("undo:")), "z"), (t("실행 복귀", "Redo"), Selector(("redo:")), "Z"), ("", nil, ""),
                               (t("오려두기", "Cut"), #selector(NSText.cut(_:)), "x"), (t("복사하기", "Copy"), #selector(NSText.copy(_:)), "c"),
                               (t("붙여넣기", "Paste"), #selector(NSText.paste(_:)), "v"), (t("전체 선택", "Select All"), #selector(NSText.selectAll(_:)), "a")])
        add(t("윈도우", "Window"), [(t("최소화", "Minimize"), #selector(NSWindow.performMiniaturize(_:)), "m"), (t("닫기", "Close"), #selector(NSWindow.performClose(_:)), "w")])
        NSApp.mainMenu = bar
    }

    @objc private func about() { NSApp.orderFrontStandardAboutPanel(options: [.version: ""]) }   // 판 번호를 한 번만 적게
}
