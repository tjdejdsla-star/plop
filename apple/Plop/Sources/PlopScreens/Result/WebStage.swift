import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import WebKit

/// AI 가 만든 웹 화면. 가둔 틀 안에서만 돈다.
///
/// 화면은 `sandbox` 가 걸린 iframe 에 담긴다. 그 안의 스크립트는 돌지만 제 주소가 없는 것으로 다뤄져 본체의 다른 자리를 읽지 못하고,
/// 앱의 손도 닿지 않는다. 눌러서 나가는 링크만 브라우저로 연다. 이 웹보기는 아무것도 저장하지 않는다.
struct WebStage: View {
    let media: Media
    /// 컴퓨터 화면 너비로 그려 줄여 보인다.
    let isWide: Bool
    /// 이 크기의 화면으로 그려 칸에 맞게 줄인다.
    var device: CGSize?
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        GeometryReader { space in
            WebFrame(html: Self.frame(media, wide: isWide && space.size.width < 1024 ? space.size.width / 1024 : nil, on: device.map { ($0, space.size.width / $0.width) }), gate: plop.media.gate) { open($0) }
        }
        .ignoresSafeArea(edges: .bottom)
        .id(media)
    }

    /// 바깥 틀. 스크립트가 없는 빈 쪽에 iframe 하나만 있다.
    static func frame(_ media: Media, wide scale: CGFloat?, on device: (size: CGSize, scale: CGFloat)? = nil) -> String {
        let address = (Loader.url(media)?.absoluteString ?? "about:blank").replacing("&", with: "&amp;").replacing("\"", with: "&quot;")
        let size = device.map { "width:\($0.size.width)px;height:\($0.size.height)px;transform:scale(\($0.scale));transform-origin:0 0" } ?? scale.map { "width:1024px;height:calc(100% / \($0));transform:scale(\($0));transform-origin:0 0" } ?? "width:100%;height:100%"
        return """
            <!doctype html><meta name="viewport" content="width=device-width,initial-scale=1">
            <style>html,body{margin:0;height:100%;overflow:hidden}iframe{border:0;display:block;\(size)}</style>
            <iframe sandbox="allow-scripts allow-popups" referrerpolicy="no-referrer" src="\(address)"></iframe>
            """
    }
}

#if os(macOS)
private typealias FrameBase = NSViewRepresentable
#else
private typealias FrameBase = UIViewRepresentable
#endif

private struct WebFrame: FrameBase {
    let html: String
    let gate: () -> any WKURLSchemeHandler
    let open: (URL) -> Void

    func makeCoordinator() -> Guard { Guard() }

    private func make(_ context: Context) -> WKWebView {
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = .nonPersistent()
        setup.setURLSchemeHandler(gate(), forURLScheme: Loader.scheme)
        // 소리와 영상은 누를 때만
        setup.mediaTypesRequiringUserActionForPlayback = .all
        setup.preferences.javaScriptCanOpenWindowsAutomatically = false
        let web = Paper(frame: .zero, configuration: setup)
        web.navigationDelegate = context.coordinator
        web.uiDelegate = context.coordinator
        web.allowsLinkPreview = false
        return web
    }

    private func update(_ web: WKWebView, _ context: Context) {
        context.coordinator.open = open
        guard context.coordinator.shown != html else { return }
        context.coordinator.shown = html
        web.loadHTMLString(html, baseURL: nil)
    }

    #if os(macOS)
    func makeNSView(context: Context) -> WKWebView { make(context) }
    func updateNSView(_ web: WKWebView, context: Context) { update(web, context) }
    #else
    func makeUIView(context: Context) -> WKWebView { make(context) }
    func updateUIView(_ web: WKWebView, context: Context) { update(web, context) }
    #endif

    /// 틀 밖으로 나가려는 것을 막는다. 사람이 누른 링크만 브라우저로 넘긴다.
    final class Guard: NSObject, WKNavigationDelegate, WKUIDelegate {
        var shown: String?
        var open: (URL) -> Void = { _ in }

        func webView(_ view: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
            guard let url = action.request.url else { return .cancel }
            if url.scheme == Loader.scheme || url.scheme == "about" { return .allow }
            leave(url, action, view)
            return .cancel
        }

        func webView(
            _ view: WKWebView, createWebViewWith setup: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures
        ) -> WKWebView? {
            if let url = action.request.url { leave(url, action, view) }
            return nil
        }

        private func leave(_ url: URL, _ action: WKNavigationAction, _ view: WKWebView) {
            // 스크립트가 링크를 대신 누를 수도 있다. 사람이 방금 누른 것만 따라간다
            guard action.navigationType == .linkActivated, (view as? Paper)?.isPressed == true, ["http", "https", "mailto"].contains(url.scheme?.lowercased() ?? "") else { return }
            open(url)
        }
    }
}

/// 사람이 언제 눌렀는지 아는 웹보기.
private final class Paper: WKWebView {
    private var pressed: ContinuousClock.Instant?
    var isPressed: Bool { pressed.map { ContinuousClock.now - $0 < .seconds(1) } ?? false }

    #if os(macOS)
    override func mouseUp(with event: NSEvent) {
        pressed = .now
        super.mouseUp(with: event)
    }

    override func keyDown(with event: NSEvent) {
        pressed = .now
        super.keyDown(with: event)
    }
    #else
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        if event?.type == .touches { pressed = .now }
        return super.hitTest(point, with: event)
    }
    #endif
}
