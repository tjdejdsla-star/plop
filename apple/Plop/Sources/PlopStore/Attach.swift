import AVFoundation
import Foundation
import ImageIO
import PlopData
import UniformTypeIdentifiers

/// 쓰는 칸에 붙인 것 하나.
public struct Attached: Identifiable, Equatable, Sendable {
    public nonisolated enum Kind: Sendable { case picture, film, sound, paper }

    public let id: UUID
    public var file: Line.Attachment
    /// 그림이나 영상이면 줄여 둔 작은 그림(JPEG).
    public var thumb: Data?
    /// 방금 담은 목소리면 그 길이(초).
    public var seconds: Int?
    /// 쓴 말이 가리켜 사진첩에서 찾아 붙인 것인가.
    public var isFound = false

    public nonisolated var kind: Kind {
        switch file.type.prefix(while: { $0 != "/" }) {
        case "image": .picture
        case "video": .film
        case "audio": .sound
        default: .paper
        }
    }

    /// 붙인 것을 부르는 이름.
    public nonisolated var name: String {
        switch kind {
        case .picture: isFound ? say("찾아 붙인 사진") : say("사진")
        case .film: say("영상")
        case .paper: file.name
        case .sound: seconds.map(clock) ?? say("음성")
        }
    }

    private nonisolated func clock(_ seconds: Int) -> String {
        let time = Duration.seconds(seconds).formatted(.time(pattern: .minuteSecond))
        return file.transcript == nil ? say("\(time) 받아쓰기 없음") : time
    }
}

/// 붙일 것을 읽고 다듬는다. 큰 사진과 영상은 줄이고, 본체가 받지 않는 것은 보내기 전에 거른다.
public nonisolated enum Attach {
    /// 한 번에 붙이는 개수.
    public static let most = 6
    private static let each = 20 << 20
    private static let film = 70 << 20
    /// 모두 더한 크기. 본체가 요청 하나에 받는 100MB 를 글자로 바꾸기 앞의 크기로 친 것이다.
    static let all = 72 << 20
    /// 사진의 긴 변.
    private static let side = 2048
    /// 이보다 작은 그림은 그대로 보낸다.
    private static let small = 1 << 20

    private static let sounds = [
        "m4a": "audio/m4a", "aac": "audio/aac", "mp3": "audio/mpeg", "wav": "audio/wav", "ogg": "audio/ogg", "oga": "audio/ogg", "webm": "audio/webm",
    ]
    private static let papers: Set<String> = ["pdf", "hwp", "hwpx", "doc", "docx", "pptx", "xlsx", "txt", "md", "csv", "rtf"]

    public enum Refusal: Error, Sendable, Equatable {
        case tooMany, tooMuch, unfit, unreadable
        /// 담은 목소리가 1초도 안 된다.
        case short
        /// 말한 그림을 찾으려 했지만 사진첩을 볼 수 없다. 글은 그대로 보냈다.
        case shut

        public var title: String {
            switch self {
            case .tooMany: say("한 번에 여섯 개까지 붙일 수 있어요")
            case .shut: say("텍스트만 전송됨")
            default: say("붙이지 못했어요")
            }
        }

        public var line: String {
            switch self {
            case .tooMany: say("남은 자리에 맞춰 앞에서부터 준비해요. 나머지는 나눠서 보내 주세요.")
            case .tooMuch: say("한 번에 모두 72MB까지예요. 나눠서 보내 주세요.")
            case .unfit: say("사진, 영상, 음성, 문서(pdf·한글·워드 등)만 붙일 수 있어요. 하나에 20MB(영상은 70MB)까지예요.")
            case .unreadable: say("선택한 사진이나 영상을 읽지 못했어요. 다시 선택해 주세요.")
            case .short: say("녹음이 너무 짧았어요")
            case .shut: say("스크린샷 첨부는 설정 › 앱 › plop › 사진에서 허용하세요.")
            }
        }
    }

    @concurrent public static func read(_ url: URL) async throws(Refusal) -> Attached {
        let isOpened = url.startAccessingSecurityScopedResource()
        defer { if isOpened { url.stopAccessingSecurityScopedResource() } }
        let facts = try? url.resourceValues(forKeys: [.fileSizeKey, .contentTypeKey])
        let type = facts?.contentType ?? UTType(filenameExtension: url.pathExtension) ?? .data
        let ext = url.pathExtension.lowercased()
        if type.conforms(to: .movie) { return try await shorten(url) }
        let isPicture = type.conforms(to: .image)
        // 사진은 줄이면 들어갈 수 있다. 다른 것은 읽기 전에 거른다
        guard isPicture || (sounds[ext] != nil || papers.contains(ext)) && (facts?.fileSize ?? 0) <= each else { throw .unfit }
        guard let data = try? Data(contentsOf: url), !data.isEmpty else { throw .unfit }
        guard !isPicture else { return try make(data, name: url.lastPathComponent, type: type) }
        guard data.count <= each else { throw .unfit }
        // 문서는 이름의 끝으로 가린다. 종류를 부르는 말은 기기마다 다르다
        return Attached(id: UUID(), file: Line.Attachment(name: url.lastPathComponent, type: sounds[ext] ?? "application/octet-stream", data: data))
    }

    @concurrent public static func picture(_ data: Data, type: UTType, named name: String) async throws(Refusal) -> Attached {
        try make(data, name: name, type: type)
    }

    /// 방금 담은 목소리. said 는 이 기기에서 받아쓴 글이다. 본체가 도는 컴퓨터에는 받아쓰는 도구가 없다.
    @concurrent public static func voice(_ url: URL, seconds: Int, said: String?) async throws(Refusal) -> Attached {
        var mine = try await read(url)
        mine.file.transcript = said
        mine.seconds = seconds
        return mine
    }

    // MARK: 줄이기

    private static func make(_ data: Data, name: String, type: UTType) throws(Refusal) -> Attached {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil), let thumb = shrink(source, to: 160) else { throw .unfit }
        let isPlain = type == .jpeg || type == .png || type == .webP || type == .gif
        if isPlain, data.count <= small, longest(source) <= side {
            return Attached(id: UUID(), file: Line.Attachment(name: name, type: type.preferredMIMEType ?? "image/jpeg", data: data), thumb: jpeg(thumb))
        }
        guard let less = shrink(source, to: side).flatMap(jpeg), less.count <= each else { throw .unfit }
        let short = (name as NSString).deletingPathExtension
        return Attached(id: UUID(), file: Line.Attachment(name: "\(short).jpg", type: "image/jpeg", data: less), thumb: jpeg(thumb))
    }

    /// 영상은 장면과 말을 알아볼 만큼만 남긴다.
    private static func shorten(_ url: URL) async throws(Refusal) -> Attached {
        let asset = AVURLAsset(url: url)
        let out = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).mp4")
        defer { try? FileManager.default.removeItem(at: out) }
        guard let maker = AVAssetExportSession(asset: asset, presetName: AVAssetExportPreset960x540) else { throw .unfit }
        do { try await maker.export(to: out, as: .mp4) } catch { throw .unfit }
        guard let data = try? Data(contentsOf: out), !data.isEmpty, data.count <= film else { throw .unfit }
        let camera = AVAssetImageGenerator(asset: asset)
        camera.appliesPreferredTrackTransform = true
        camera.maximumSize = CGSize(width: 160, height: 160)
        let thumb = try? await camera.image(at: .zero).image
        return Attached(id: UUID(), file: Line.Attachment(name: "\(say("영상")).mp4", type: "video/mp4", data: data), thumb: thumb.flatMap(jpeg))
    }

    /// 붙인 그림의 작은 모습.
    public static func thumb(_ file: Line.Attachment) -> Data? {
        guard file.type.hasPrefix("image/"), let source = CGImageSourceCreateWithData(file.data as CFData, nil) else { return nil }
        return shrink(source, to: 160).flatMap(jpeg)
    }

    private static func longest(_ source: CGImageSource) -> Int {
        let facts = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        return max(facts?[kCGImagePropertyPixelWidth] as? Int ?? 0, facts?[kCGImagePropertyPixelHeight] as? Int ?? 0)
    }

    private static func shrink(_ source: CGImageSource, to side: Int) -> CGImage? {
        let how: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary)
    }

    private static func jpeg(_ image: CGImage) -> Data? {
        let out = NSMutableData()
        guard let file = CGImageDestinationCreateWithData(out, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(file, image, [kCGImageDestinationLossyCompressionQuality: 0.86] as CFDictionary)
        return CGImageDestinationFinalize(file) ? out as Data : nil
    }
}
