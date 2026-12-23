import AVFoundation
import PDFKit
import PlopData
import PlopStore
import WebKit

/// 그림이 아닌 결과물(웹 화면, PDF, 영상, svg)의 첫 모습을 그림으로 떠서, 다른 그림과 같은 길로 보인다.
///
/// 어디서 무엇을 뜰지는 그림의 주소에 적는다. 앞의 것을 가져오지 못하면 뒤의 것으로 간다.
///     "/done/22/thumb web:640x224:/jobs/22/file"
@MainActor final class Poster {
    private let loader: Loader
    private let kept = NSCache<NSString, NSData>()
    /// 웹보기는 무겁다. 한 번에 하나만 켠다.
    private var last: Task<Void, Never>?

    init(_ loader: Loader) {
        self.loader = loader
        kept.totalCostLimit = 24 << 20
    }

    /// 이 결과물의 작은 그림을 어디서 얻을지. 뜰 것이 없으면 nil.
    nonisolated static func address(_ show: Show, wide: Bool) -> String? {
        let own: String? = show.media.flatMap { media in
            let side = wide ? "640x224" : "600x448"
            return switch show.kind {
            case .page: "web:\(side):\(media.path)"
            case .pdf: "pdf:\(side):\(media.path)"
            case .video: "film:\(media.path)"
            case .image: media.path
            default: nil
            }
        }
        // 그림은 제 것이 가장 또렷하고, 나머지는 본체가 미리 떠 둔 것이 빠르다
        let all = (show.kind == .image ? [own, show.thumb?.path] : [show.thumb?.path, own]).compactMap(\.self)
        return all.isEmpty ? nil : all.joined(separator: " ")
    }

    func bytes(_ address: String) async -> Data? {
        for part in address.split(separator: " ") {
            if let found = await one(String(part)) { return found }
        }
        return nil
    }

    private func one(_ part: String) async -> Data? {
        if let known = kept.object(forKey: part as NSString) { return known as Data }
        if let old = await loader.drawn.find(part) {
            keep(old.data, part)
            if old.isOld { Task { await draw(part) } }
            return old.data
        }
        return await draw(part)
    }

    private func keep(_ data: Data, _ part: String) {
        kept.setObject(data as NSData, forKey: part as NSString, cost: data.count)
    }

    /// 새로 떠서 메모리와 기기에 남긴다. 이미 그림인 것은 그대로 준다.
    @discardableResult private func draw(_ part: String) async -> Data? {
        let made: Data?
        if part.hasPrefix("film:") {
            made = await film(Media(String(part.dropFirst(5))))
        } else if part.hasPrefix("web:") || part.hasPrefix("pdf:") {
            let cut = part.dropFirst(4).split(separator: ":", maxSplits: 1)
            let side = cut[0].split(separator: "x").compactMap { Double($0) }
            guard cut.count == 2, side.count == 2, let media = Media(String(cut[1])) else { return nil }
            let size = CGSize(width: side[0], height: side[1])
            if part.hasPrefix("web:") {
                made = await inTurn { await Snapshot.page(media, size, self.loader.gate()) }
            } else {
                guard let data = try? await loader.data(media) else { return nil }
                made = await Self.paper(data, size)
            }
        } else {
            guard let media = Media(part), let data = try? await loader.data(media) else { return nil }
            guard Self.isDrawing(data) else { return data }
            made = await inTurn { await Snapshot.drawing(media, self.loader.gate()) }
        }
        if let made {
            keep(made, part)
            await loader.drawn.keep(made, for: part)
        }
        return made
    }

    private func inTurn(_ work: @escaping @MainActor () async -> Data?) async -> Data? {
        let before = last
        let task = Task { () -> Data? in
            await before?.value
            return await work()
        }
        last = Task { _ = await task.value }
        return await task.value
    }

    /// svg 는 그림을 푸는 쪽이 읽지 못한다.
    private nonisolated static func isDrawing(_ data: Data) -> Bool {
        guard let first = data.first(where: { ![0x20, 0x0A, 0x0D, 0x09, 0xEF, 0xBB, 0xBF].contains($0) }), first == UInt8(ascii: "<") else { return false }
        return data.prefix(1024).range(of: Data("<svg".utf8)) != nil
    }

    /// 첫 쪽의 위쪽만. 가운데를 자르면 빈 종이만 보일 때가 많다.
    @concurrent private nonisolated static func paper(_ data: Data, _ size: CGSize) async -> Data? {
        guard let page = PDFDocument(data: data)?.page(at: 0) else { return nil }
        let box = page.bounds(for: .cropBox)
        let scale = 1200 / max(box.width, 1)
        let whole = page.thumbnail(of: CGSize(width: box.width * scale, height: box.height * scale), for: .cropBox).picture
        let part = CGRect(x: 0, y: 0, width: whole?.width ?? 0, height: Int(CGFloat(whole?.width ?? 0) * size.height / size.width))
        return whole?.cropping(to: part)?.png
    }

    private func film(_ media: Media?) async -> Data? {
        guard let media, let asset = loader.film(media) else { return nil }
        let camera = AVAssetImageGenerator(asset: asset)
        camera.appliesPreferredTrackTransform = true
        camera.maximumSize = CGSize(width: 1200, height: 1200)
        // 첫 장은 까만 화면일 때가 많다
        let at = CMTime(seconds: 0.5, preferredTimescale: 600)
        return (try? await camera.image(at: at))?.image.png
    }
}

/// 보이지 않는 웹보기로 한 장 뜬다. 결과 화면의 웹 틀과 똑같이 가둔다.
@MainActor private final class Snapshot: NSObject, WKNavigationDelegate {
    private var waiting: CheckedContinuation<Bool, Never>?

    static func page(_ media: Media, _ size: CGSize, _ gate: any WKURLSchemeHandler) async -> Data? {
        await Snapshot().take(WebStage.frame(media, wide: nil), size, gate, fits: false)
    }

    static func drawing(_ media: Media, _ gate: any WKURLSchemeHandler) async -> Data? {
        guard let address = Loader.url(media)?.absoluteString.replacing("&", with: "&amp;").replacing("\"", with: "&quot;") else { return nil }
        // 그림으로 불러온 svg 안의 스크립트는 돌지 않는다
        let html = "<!doctype html><style>html,body{margin:0;background:#fff}img{display:block;width:900px}</style><img src=\"\(address)\">"
        return await Snapshot().take(html, CGSize(width: 900, height: 600), gate, fits: true)
    }

    private func take(_ html: String, _ size: CGSize, _ gate: any WKURLSchemeHandler, fits: Bool) async -> Data? {
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = .nonPersistent()
        setup.setURLSchemeHandler(gate, forURLScheme: Loader.scheme)
        setup.mediaTypesRequiringUserActionForPlayback = .all
        setup.preferences.javaScriptCanOpenWindowsAutomatically = false
        let web = WKWebView(frame: CGRect(origin: .zero, size: size), configuration: setup)
        web.navigationDelegate = self
        guard await loads(web, html) else { return nil }
        if fits, let tall = try? await web.evaluateJavaScript("document.images[0].offsetHeight") as? Double, tall > 0 {
            web.frame.size.height = min(tall, 1800)
        }
        // 글꼴과 처음 움직임이 자리를 잡을 틈
        try? await Task.sleep(for: .milliseconds(350))
        let how = WKSnapshotConfiguration()
        how.snapshotWidth = NSNumber(value: Double(size.width) * 1.5)
        return try? await web.takeSnapshot(configuration: how).picture?.png
    }

    private func loads(_ web: WKWebView, _ html: String) async -> Bool {
        let limit = Task {
            try? await Task.sleep(for: .seconds(8))
            if !Task.isCancelled { done(false) }
        }
        defer { limit.cancel() }
        return await withCheckedContinuation { waiting = $0; web.loadHTMLString(html, baseURL: nil) }
    }

    private func done(_ well: Bool) {
        waiting?.resume(returning: well)
        waiting = nil
    }

    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) { done(true) }
    func webView(_ view: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) { done(false) }
    func webView(_ view: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) { done(false) }
    func webViewWebContentProcessDidTerminate(_ view: WKWebView) { done(false) }

    func webView(_ view: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        [Loader.scheme, "about"].contains(action.request.url?.scheme ?? "") ? .allow : .cancel
    }
}

private nonisolated extension CGImage {
    var png: Data? {
        let data = NSMutableData()
        guard let pen = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(pen, self, nil)
        return CGImageDestinationFinalize(pen) ? data as Data : nil
    }
}

#if os(macOS)
private nonisolated extension NSImage {
    var picture: CGImage? { cgImage(forProposedRect: nil, context: nil, hints: nil) }
}
#else
private nonisolated extension UIImage {
    var picture: CGImage? { cgImage }
}
#endif
