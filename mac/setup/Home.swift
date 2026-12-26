import AppKit
import Security
import WebKit

extension Setup {
    /// 다 끝났다. plop 의 Mac 앱이 도는 macOS 면 제자리에 놓고 열고, 아니면 이 창이 plop 화면이 된다
    func goHome() async {
        let lang = ko ? "ko" : "en"
        let spot = await Task.detached { Place.app(lang) }.value
        if let spot, await hand(over: spot) { return }
        Place.sweep()
        let home = Home(in: window, t)
        self.home = home
        window = home.window
        web = nil   // 처음 화면은 여기서 끝난다
        home.window.delegate = self
        await home.start()
    }

    /// 새로 연 앱의 창이 나타나면 물러난다
    private func hand(over spot: URL) async -> Bool {
        let how = NSWorkspace.OpenConfiguration()
        how.createsNewApplicationInstance = true
        guard let app = try? await NSWorkspace.shared.openApplication(at: spot, configuration: how) else { return false }
        for _ in 0..<80 where window != nil {
            if Place.hasWindow(app.processIdentifier) { break }
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        if let window { await NSAnimationContext.runAnimationGroup { $0.duration = 0.2; window.animator().alphaValue = 0 } }
        Place.sweep()
        NSApp.terminate(nil)
        return true
    }
}

/// 응용 프로그램 폴더에 앱을 놓는 일. 받은 디스크에서 바로 열어도 되게, 옮기는 일은 모두 여기서 한다
enum Place {
    private static let folders = [URL(fileURLWithPath: "/Applications"), URL(fileURLWithPath: NSHomeDirectory() + "/Applications")]
    private static let old = ".plop-setup.app"
    private static let me = Bundle.main.bundleURL
    private static let inside = Bundle.main.resourceURL!.appendingPathComponent("mac/plop.app")   // macOS 26 이상에서 도는 Mac 앱
    private static let spare = FileManager.default.temporaryDirectory.appendingPathComponent("plop-setup-\(getpid())/plop.app")

    static func settled(_ app: URL) -> Bool { folders.contains { $0.path == app.deletingLastPathComponent().path } }

    /// 열어야 할 앱의 자리. 이 창이 그대로 plop 화면이 되면 될 때는 없음
    static func app(_ lang: String) -> URL? {
        if runs(inside) {
            if let mac = there({ isMac($0) }) { return mac }   // 새 판으로 바꾸는 일은 설치 스크립트가 했다(install.command 의 update_app)
            if speaks(inside, lang) { return put(inside) }
        }
        if settled(me) { return nil }
        return there { isMe($0) } ?? put(local())
    }

    /// 깔고 나면 이 앱도 제자리에. 설정을 하다 닫아도 응용 프로그램 폴더에서 이어 연다
    static func keep() {
        guard !settled(me), there({ isMac($0) || isMe($0) }) == nil else { return }
        _ = put(local())
    }

    /// 까는 데 쓸 이 앱의 자리. 디스크에서 바로 열었으면 Mac 안에 옮겨 적은 것을 건넨다: 디스크의 파일을 다른 프로그램(스크립트)이 읽으면
    /// macOS 가 이동식 볼륨을 열어도 되는지 물을 수 있다
    static func local() -> URL {
        let fm = FileManager.default
        if settled(me) { return me }
        if fm.fileExists(atPath: spare.path) { return spare }
        do {
            try fm.createDirectory(at: spare.deletingLastPathComponent(), withIntermediateDirectories: true)
            try fm.copyItem(at: me, to: spare)
            trust(spare)
            return spare
        } catch {
            NSLog("plop: %@", error.localizedDescription)
            forget()
            return me
        }
    }

    static func forget() { try? FileManager.default.removeItem(at: spare.deletingLastPathComponent()) }

    private static func there(_ fits: (URL) -> Bool) -> URL? { folders.map { $0.appendingPathComponent("plop.app") }.first(where: fits) }
    private static func isMac(_ app: URL) -> Bool { runs(app) && id(app) != Bundle.main.bundleIdentifier }
    private static func isMe(_ app: URL) -> Bool {   // 이보다 옛 판이면 바꿔 놓는다
        id(app) == Bundle.main.bundleIdentifier && !Installed.newer(Installed.mine, than: Installed.version(app.appendingPathComponent("Contents/Resources/app").path))
    }

    /// 옆에 놓고 살펴본 뒤 plop.app 자리로 옮긴다. 그 자리에 이 앱이 있으면 숨은 이름으로 비켜 준다
    private static func put(_ source: URL) -> URL? {
        let fm = FileManager.default
        let dir = fm.isWritableFile(atPath: folders[0].path) ? folders[0] : folders[1]
        let spot = dir.appendingPathComponent("plop.app"), new = dir.appendingPathComponent(".plop-new.app"), aside = dir.appendingPathComponent(old)
        do {
            try fm.createDirectory(at: dir, withIntermediateDirectories: true)
            for left in [new, aside] where fm.fileExists(atPath: left.path) { try fm.removeItem(at: left) }
            if source == spare { try fm.moveItem(at: source, to: new) } else { try fm.copyItem(at: source, to: new) }
            trust(new)
            guard sound(new) else { throw CocoaError(.executableNotLoadable) }
            let was = fm.fileExists(atPath: spot.path)
            if was { try fm.moveItem(at: spot, to: aside) }
            do { try fm.moveItem(at: new, to: spot) } catch {
                if was { try? fm.moveItem(at: aside, to: spot) }
                throw error
            }
            LSRegisterURL(spot as CFURL, true)
            return spot
        } catch {
            NSLog("plop: %@", error.localizedDescription)
            try? fm.removeItem(at: new)
            return nil
        }
    }

    /// 비켜 둔 앱을 치우고 다 쓴 디스크를 꺼낸다. 디스크에서 연 앱은 꺼져야 디스크를 놓으므로 조금 뒤에, 될 때까지 몇 번
    static func sweep() {
        let left = folders.map { $0.appendingPathComponent(old).path }.filter { FileManager.default.fileExists(atPath: $0) }
        let eject = "{ /usr/bin/hdiutil detach \"$d\" || /usr/sbin/diskutil eject \"$d\"; } >/dev/null 2>&1"   // macOS 27 은 hdiutil 대신 diskutil 을 쓰라고 한다
        for (todo, what) in [("rm -rf \"$@\"", left), ("for d; do for n in 1 2 3 4 5 6 7 8 9; do \(eject) && break; sleep 2; done; done", disks())] where !what.isEmpty {
            let task = Process()
            task.executableURL = URL(fileURLWithPath: "/bin/sh")
            task.arguments = ["-c", "sleep 2; " + todo, "sh"] + what
            try? task.run()
        }
    }

    /// 열려 있는 plop 디스크. 시스템의 표에서 이름만 읽는다: 디스크들을 들여다보면 macOS 가 이동식 볼륨을 열어도 되는지 묻는다
    private static func disks() -> [String] {
        var table: UnsafeMutablePointer<statfs>?
        let count = Int(getmntinfo(&table, MNT_NOWAIT))
        guard count > 0, let table else { return [] }
        return (0..<count).compactMap { i in
            let path = withUnsafeBytes(of: table[i].f_mntonname) { String(decoding: $0.prefix(while: { $0 != 0 }), as: UTF8.self) }
            let flags = Int32(bitPattern: table[i].f_flags) & (MNT_RDONLY | MNT_DONTBROWSE)
            return flags == MNT_RDONLY && path.range(of: "^/Volumes/plop( [0-9]+)?$", options: .regularExpression) != nil ? path : nil
        }
    }

    private static func info(_ app: URL) -> NSDictionary? { NSDictionary(contentsOf: app.appendingPathComponent("Contents/Info.plist")) }   // Bundle 은 자리마다 한 번 읽은 것을 기억해 바꾼 뒤에 틀린다
    private static func id(_ app: URL) -> String? { info(app)?["CFBundleIdentifier"] as? String }

    /// 이 macOS 에서 도는 앱인가
    private static func runs(_ app: URL) -> Bool {
        guard let low = info(app)?["LSMinimumSystemVersion"] as? String else { return false }
        let n = low.split(separator: ".").compactMap { Int($0) } + [0, 0, 0]
        return ProcessInfo.processInfo.isOperatingSystemAtLeast(OperatingSystemVersion(majorVersion: n[0], minorVersion: n[1], patchVersion: n[2]))
    }

    /// 그 말로 된 화면이 있는 앱인가. Mac 앱에 아직 없는 말이면 그 말로 나오는 이 창이 plop 화면이 된다
    private static func speaks(_ app: URL, _ lang: String) -> Bool {
        (info(app)?["CFBundleDevelopmentRegion"] as? String)?.hasPrefix(lang) == true
            || FileManager.default.fileExists(atPath: app.appendingPathComponent("Contents/Resources/\(lang).lproj").path)
    }

    /// 사람이 이미 열어도 된다고 한 앱에서 나온 것이라 "인터넷에서 받은 앱" 표시를 뗀다. 안 떼면 똑같은 것을 한 번 더 묻는다
    private static func trust(_ app: URL) {
        let all = FileManager.default.enumerator(at: app, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL } ?? []
        for file in [app] + all { removexattr(file.path, "com.apple.quarantine", XATTR_NOFOLLOW) }
    }

    private static func sound(_ app: URL) -> Bool {
        var code: SecStaticCode?
        guard SecStaticCodeCreateWithPath(app as CFURL, [], &code) == errSecSuccess, let code else { return false }
        return SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate), nil) == errSecSuccess
    }

    static func hasWindow(_ pid: pid_t) -> Bool {
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        return all.contains { info in
            guard (info[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value == pid, let box = info[kCGWindowBounds as String] as? NSDictionary, let r = CGRect(dictionaryRepresentation: box) else { return false }
            return r.width > 300 && r.height > 300
        }
    }
}

/// Mac 앱이 돌지 않는 macOS(26 미만)이거나 Mac 앱에 그 말이 아직 없으면: 이 창이 plop 화면이다. 주소는 이 Mac 의 plop 하나뿐이고, 바깥 주소는 쓰던 브라우저로 보낸다
@MainActor
final class Home: NSObject, WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate {
    let window: NSWindow
    private let web: WKWebView
    private let t: (String, String) -> String
    private static let outside = ["http", "https", "mailto", "tel"]   // 쓰던 앱으로 보내는 주소

    init(in old: NSWindow?, _ t: @escaping (String, String) -> String) {
        self.t = t
        let config = WKWebViewConfiguration()
        config.mediaTypesRequiringUserActionForPlayback = []
        web = WKWebView(frame: NSRect(x: 0, y: 0, width: 1180, height: 780), configuration: config)
        window = old ?? NSWindow(contentRect: web.frame, styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
        super.init()
        web.navigationDelegate = self
        web.uiDelegate = self
        web.allowsBackForwardNavigationGestures = false
        web.setValue(false, forKey: "drawsBackground")
    }

    func start() async {
        let screen = (window.screen ?? NSScreen.main)?.visibleFrame ?? window.frame
        let size = NSSize(width: min(1180, screen.width - 40), height: min(780, screen.height - 40)), was = window.isVisible
        window.title = "plop"
        window.isReleasedWhenClosed = false
        window.backgroundColor = Setup.paper
        window.contentView = NSView()   // 앞 화면을 걷고 빈 종이로 커진 다음 plop 화면을 얹는다
        window.styleMask = [.titled, .closable, .miniaturizable, .resizable]
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.minSize = NSSize(width: 760, height: 520)
        window.setFrame(NSRect(x: screen.midX - size.width / 2, y: screen.midY - size.height / 2, width: size.width, height: size.height), display: true, animate: was)
        window.contentView = web
        window.setFrameAutosaveName("plop")
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(web)
        NSApp.activate(ignoringOtherApps: true)
        load()
    }

    private func load() { if let url = URL(string: Server.address + "/") { web.load(URLRequest(url: url)) } }

    private func ours(_ url: URL?) -> Bool { url.map { "\($0.scheme ?? "")://\($0.host ?? ""):\($0.port ?? 80)" == Server.address } ?? false }

    // MARK: 오가기

    func webView(_ web: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        if action.shouldPerformDownload { return .download }
        guard let url = action.request.url, Self.outside.contains(url.scheme ?? ""), !ours(url) else { return .allow }
        if action.targetFrame?.isMainFrame != false { NSWorkspace.shared.open(url); return .cancel }
        return .allow
    }

    func webView(_ web: WKWebView, decidePolicyFor answer: WKNavigationResponse) async -> WKNavigationResponsePolicy {
        let kind = (answer.response as? HTTPURLResponse)?.value(forHTTPHeaderField: "Content-Disposition") ?? ""
        return answer.canShowMIMEType && !kind.lowercased().hasPrefix("attachment") ? .allow : .download
    }

    func webView(_ web: WKWebView, createWebViewWith config: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if let url = action.request.url, Self.outside.contains(url.scheme ?? "") { NSWorkspace.shared.open(url) }
        return nil
    }

    /// 서버가 새 판으로 바뀌는 동안에는 잠깐 안 열린다
    func webView(_ web: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        guard (error as? URLError)?.code != .cancelled else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.load() }
    }

    func webViewWebContentProcessDidTerminate(_ web: WKWebView) { load() }

    // MARK: 화면이 띄우는 창

    private func alert(_ text: String, _ buttons: [String]) async -> Bool {
        let a = NSAlert()
        a.messageText = text
        buttons.forEach { a.addButton(withTitle: $0) }
        return await a.beginSheetModal(for: window) == .alertFirstButtonReturn
    }

    func webView(_ web: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async {
        _ = await alert(message, [t("확인", "OK")])
    }

    func webView(_ web: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async -> Bool {
        await alert(message, [t("확인", "OK"), t("취소", "Cancel")])
    }

    func webView(_ web: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters, initiatedByFrame frame: WKFrameInfo) async -> [URL]? {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = parameters.allowsMultipleSelection
        panel.canChooseDirectories = parameters.allowsDirectories
        return await panel.beginSheetModal(for: window) == .OK ? panel.urls : nil
    }

    func webView(_ web: WKWebView, decideMediaCapturePermissionsFor origin: WKSecurityOrigin, initiatedBy frame: WKFrameInfo, type: WKMediaCaptureType) async -> WKPermissionDecision {
        type == .microphone && origin.host == "127.0.0.1" ? .grant : .deny   // 마이크를 쓸지는 macOS 가 한 번 묻는다
    }

    // MARK: 받기

    func webView(_ web: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) { download.delegate = self }
    func webView(_ web: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) { download.delegate = self }

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse, suggestedFilename: String) async -> URL? {
        guard let folder = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first else { return nil }
        let name = suggestedFilename as NSString, tail = name.pathExtension.isEmpty ? "" : "." + name.pathExtension
        var spot = folder.appendingPathComponent(suggestedFilename), n = 2
        while FileManager.default.fileExists(atPath: spot.path) { spot = folder.appendingPathComponent("\(name.deletingPathExtension) \(n)\(tail)"); n += 1 }
        saved[ObjectIdentifier(download)] = spot
        return spot
    }

    private var saved: [ObjectIdentifier: URL] = [:]

    func downloadDidFinish(_ download: WKDownload) {
        guard let spot = saved.removeValue(forKey: ObjectIdentifier(download)) else { return }
        NSWorkspace.shared.activateFileViewerSelecting([spot])
    }
}
