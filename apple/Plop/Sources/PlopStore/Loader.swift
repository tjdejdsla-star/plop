import AVFoundation
import Foundation
import PlopData
import UniformTypeIdentifiers
import WebKit

/// 그림, 영상, 파일의 몸을 어느 기기에서나 같은 길로 가져온다. 폰에서는 잠긴 연결을 지난다.
public final class Loader {
    public nonisolated let transport: any Transport
    /// 앱이 떠 둔 첫 모습들.
    public nonisolated let drawn: Drawn
    /// 지금 소리를 내는 것이 누구인지. 한 번에 하나만 낸다.
    public let speaker = Speaker()
    private let kept = NSCache<NSString, NSData>()
    private var going: [Media: Task<Data, any Error>] = [:]

    init(_ transport: any Transport, keeping folder: URL? = nil) {
        self.transport = transport
        drawn = Drawn(folder)
        kept.totalCostLimit = 48 << 20
    }

    /// 그림의 몸. 같은 것을 여럿이 물어도 한 번만 가져온다.
    public func data(_ media: Media) async throws(Fault) -> Data {
        let key = media.path as NSString
        if let known = kept.object(forKey: key) { return known as Data }
        let task = going[media] ?? Task { [transport] in try await Self.fetch(media, over: transport) }
        going[media] = task
        defer { going[media] = nil }
        do {
            let data = try await task.value
            kept.setObject(data as NSData, forKey: key, cost: data.count)
            return data
        } catch {
            throw Fault(error)
        }
    }

    @concurrent private nonisolated static func fetch(_ media: Media, over transport: any Transport) async throws -> Data {
        let reply = try await transport.send(API.media(media))
        guard reply.status == 200 else { throw Fault.refused(status: reply.status, say: "") }
        return reply.body
    }

    /// 다른 앱에 보내거나 훑어보기로 열 파일. 큰 영상도 메모리에 다 올리지 않고 받아 적는다.
    @concurrent public nonisolated func file(_ media: Media, named name: String) async throws -> URL {
        let flow = try await transport.open(API.media(media))
        guard flow.status == 200 else { throw Fault.refused(status: flow.status, say: "") }
        let folder = URL.temporaryDirectory.appending(path: "plop-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let safe = name.replacing("/", with: "-")
        let file = folder.appending(path: safe.isEmpty ? "file" : safe)
        try Data().write(to: file)
        let pen = try FileHandle(forWritingTo: file)
        defer { try? pen.close() }
        for try await chunk in flow.chunks { try pen.write(contentsOf: chunk) }
        return file
    }

    // MARK: 영상과 웹 화면

    /// 본체 안의 자리를 가리키는 우리끼리의 주소. 앱 밖에서는 아무 데도 닿지 않는다.
    public nonisolated static let scheme = "plop-media"

    public nonisolated static func url(_ media: Media) -> URL? { URL(string: "\(scheme)://here\(media.path)") }

    nonisolated static func media(_ url: URL?) -> Media? {
        guard let url, url.scheme == scheme, let parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return nil }
        let query = parts.percentEncodedQuery.map { "?\($0)" } ?? ""
        return Media(parts.percentEncodedPath + query)
    }

    /// AVPlayer 가 볼 수 있는 영상. 보는 데까지만 도막으로 받는다.
    public func film(_ media: Media) -> AVURLAsset? {
        guard let url = Self.url(media) else { return nil }
        let asset = AVURLAsset(url: url)
        let reel = Reel(transport)
        asset.resourceLoader.setDelegate(reel, queue: reel.queue)
        // 영상이 살아 있는 동안 함께 살아 있어야 한다(delegate 는 약하게 잡힌다)
        objc_setAssociatedObject(asset, &Self.reelKey, reel, .OBJC_ASSOCIATION_RETAIN)
        return asset
    }

    private static var reelKey: UInt8 = 0

    /// 웹 화면이 `plop-media:` 주소를 이 길로 읽게 한다.
    public func gate() -> any WKURLSchemeHandler { Gate(transport) }
}

/// 영상 플레이어의 도막 요청을 본체에 전한다.
private nonisolated final class Reel: NSObject, AVAssetResourceLoaderDelegate, @unchecked Sendable {
    let queue = DispatchQueue(label: "plop.reel")
    private let transport: any Transport
    /// `queue` 에서만 만진다.
    private var tasks: [ObjectIdentifier: Task<Void, Never>] = [:]

    init(_ transport: any Transport) {
        self.transport = transport
    }

    func resourceLoader(_ loader: AVAssetResourceLoader, shouldWaitForLoadingOfRequestedResource request: AVAssetResourceLoadingRequest) -> Bool {
        guard let media = Loader.media(request.request.url) else { return false }
        let box = Box(request)
        tasks[ObjectIdentifier(request)] = Task { [transport, queue] in
            do {
                try await Self.answer(box, media, transport)
                queue.async { box.request.finishLoading() }
            } catch {
                queue.async { box.request.finishLoading(with: error) }
            }
        }
        return true
    }

    func resourceLoader(_ loader: AVAssetResourceLoader, didCancel request: AVAssetResourceLoadingRequest) {
        tasks.removeValue(forKey: ObjectIdentifier(request))?.cancel()
    }

    /// AVFoundation 이 준 요청을 다른 일에 넘기는 상자. 요청의 칸은 어느 스레드에서 채워도 된다.
    private struct Box: @unchecked Sendable {
        let request: AVAssetResourceLoadingRequest
        init(_ request: AVAssetResourceLoadingRequest) { self.request = request }
    }

    private static func answer(_ box: Box, _ media: Media, _ transport: any Transport) async throws {
        let want = box.request.dataRequest
        let start = Int(want?.requestedOffset ?? 0)
        let length = box.request.contentInformationRequest != nil && want == nil ? 2 : want?.requestedLength ?? 2
        var call = API.media(media, bytes: start..<(start + max(1, length)))
        if want?.requestsAllDataToEndOfResource == true { call.headers["range"] = "bytes=\(start)-" }
        let flow = try await transport.open(call)
        guard flow.status == 200 || flow.status == 206 else { throw Fault.refused(status: flow.status, say: "") }
        if let info = box.request.contentInformationRequest {
            let whole = flow.headers["content-range"]?.split(separator: "/").last.flatMap { Int64($0) }
            info.contentLength = whole ?? flow.headers["content-length"].flatMap { Int64($0) } ?? 0
            info.isByteRangeAccessSupported = flow.status == 206
            info.contentType = flow.headers["content-type"].flatMap { UTType(mimeType: String($0.prefix { $0 != ";" })) }?.identifier
        }
        for try await chunk in flow.chunks {
            try Task.checkCancellation()
            want?.respond(with: chunk)
        }
    }
}

/// 웹 화면의 그림과 글을 본체에서 가져온다.
private final class Gate: NSObject, WKURLSchemeHandler {
    private let transport: any Transport
    private var tasks: [ObjectIdentifier: Task<Void, Never>] = [:]

    init(_ transport: any Transport) {
        self.transport = transport
    }

    func webView(_ view: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url, let media = Loader.media(url) else {
            return task.didFailWithError(URLError(.badURL))
        }
        var call = API.media(media)
        if let range = task.request.value(forHTTPHeaderField: "Range") { call.headers["range"] = range }
        let key = ObjectIdentifier(task)
        tasks[key] = Task { [transport] in
            do {
                let flow = try await transport.open(call)
                guard !Task.isCancelled, let head = HTTPURLResponse(url: url, statusCode: flow.status, httpVersion: nil, headerFields: flow.headers)
                else { return }
                task.didReceive(head)
                for try await chunk in flow.chunks {
                    // 그만둔 뒤에 건네면 웹킷이 앱을 끈다
                    guard !Task.isCancelled else { return }
                    task.didReceive(chunk)
                }
                guard !Task.isCancelled else { return }
                task.didFinish()
            } catch {
                guard !Task.isCancelled else { return }
                task.didFailWithError(error)
            }
            tasks[key] = nil
        }
    }

    func webView(_ view: WKWebView, stop task: any WKURLSchemeTask) {
        tasks.removeValue(forKey: ObjectIdentifier(task))?.cancel()
    }
}
