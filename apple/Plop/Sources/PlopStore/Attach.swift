import Foundation
import ImageIO
import PlopData
import UniformTypeIdentifiers

/// 쓰는 칸에 붙인 것 하나.
public struct Attached: Identifiable, Equatable, Sendable {
    public let id: UUID
    public var file: Line.Attachment
    /// 그림이면 줄여 둔 작은 그림(JPEG).
    public var thumb: Data?

    public nonisolated var isPicture: Bool { file.type.hasPrefix("image/") }
}

/// 붙일 것을 읽고 다듬는다. 큰 사진은 줄인다.
public nonisolated enum Attach {
    public static let most = 10
    static let each = 20 << 20
    static let all = 40 << 20
    /// 사진의 긴 변.
    private static let side = 2048
    /// 이보다 작은 그림은 그대로 보낸다.
    private static let small = 1 << 20

    public enum Refusal: Error, Sendable {
        case tooMany, tooBig(String), unreadable(String)

        public var line: String {
            switch self {
            case .tooMany: say("한 번에 \(Attach.most)개까지 붙일 수 있어요")
            case .tooBig(let name): say("\(name) 파일은 너무 커서 붙일 수 없어요")
            case .unreadable(let name): say("\(name) 파일을 읽지 못했어요")
            }
        }
    }

    @concurrent public static func read(_ url: URL) async throws(Refusal) -> Attached {
        let name = url.lastPathComponent
        let isOpened = url.startAccessingSecurityScopedResource()
        defer { if isOpened { url.stopAccessingSecurityScopedResource() } }
        let values = try? url.resourceValues(forKeys: [.fileSizeKey, .contentTypeKey, .isDirectoryKey])
        guard values?.isDirectory != true else { throw .unreadable(name) }
        let type = values?.contentType ?? UTType(filenameExtension: url.pathExtension) ?? .data
        // 사진은 줄이면 들어갈 수 있다. 다른 것은 읽기 전에 거른다
        if !type.conforms(to: .image), (values?.fileSize ?? 0) > each { throw .tooBig(name) }
        guard let data = try? Data(contentsOf: url) else { throw .unreadable(name) }
        return try make(data, name: name, type: type)
    }

    @concurrent public static func picture(_ data: Data, type: UTType, named name: String) async throws(Refusal) -> Attached {
        try make(data, name: name, type: type)
    }

    private static func make(_ data: Data, name: String, type: UTType) throws(Refusal) -> Attached {
        guard type.conforms(to: .image), !type.conforms(to: .svg), type != .gif, let source = CGImageSourceCreateWithData(data as CFData, nil) else {
            guard data.count <= each else { throw .tooBig(name) }
            return Attached(id: UUID(), file: Line.Attachment(name: name, type: type.preferredMIMEType ?? "application/octet-stream", data: data))
        }
        let isPlain = type == .jpeg || type == .png || type == .webP
        let thumb = shrink(source, to: 160)
        if isPlain, data.count <= small, longest(source) <= side {
            let file = Line.Attachment(name: name, type: type.preferredMIMEType ?? "image/jpeg", data: data)
            return Attached(id: UUID(), file: file, thumb: thumb)
        }
        guard let less = shrink(source, to: side) else { throw .unreadable(name) }
        guard less.count <= each else { throw .tooBig(name) }
        let short = (name as NSString).deletingPathExtension
        return Attached(id: UUID(), file: Line.Attachment(name: "\(short).jpg", type: "image/jpeg", data: less), thumb: thumb)
    }

    /// 붙인 그림의 작은 모습.
    public static func thumb(_ file: Line.Attachment) -> Data? {
        guard file.type.hasPrefix("image/"), let source = CGImageSourceCreateWithData(file.data as CFData, nil) else { return nil }
        return shrink(source, to: 160)
    }

    private static func longest(_ source: CGImageSource) -> Int {
        let facts = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        return max(facts?[kCGImagePropertyPixelWidth] as? Int ?? 0, facts?[kCGImagePropertyPixelHeight] as? Int ?? 0)
    }

    private static func shrink(_ source: CGImageSource, to side: Int) -> Data? {
        let how: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary) else { return nil }
        let out = NSMutableData()
        guard let file = CGImageDestinationCreateWithData(out, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(file, image, [kCGImageDestinationLossyCompressionQuality: 0.84] as CFDictionary)
        return CGImageDestinationFinalize(file) ? out as Data : nil
    }
}
