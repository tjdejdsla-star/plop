import CryptoKit
import Foundation
import ImageIO
import PlopData
import PlopStore
import UniformTypeIdentifiers

/// 위젯과 알림이 보이는 결과 그림. 줄여서 앱 그룹에 몇 장만 둔다.
public nonisolated struct Pictures: Sendable {
    private static let side = 800
    private let folder: URL

    public init(in root: URL = .plop) { folder = Kept.folder(in: root).appending(path: "pictures") }

    /// 적어 둔 그림. 없으면 nil.
    public func file(_ path: String) -> URL? {
        let file = place(path)
        return FileManager.default.fileExists(atPath: file.path) ? file : nil
    }

    private func place(_ path: String) -> URL {
        let name = SHA256.hash(data: Data(path.utf8)).prefix(12).map { String(format: "%02x", $0) }.joined()
        return folder.appending(path: "\(name).jpg")
    }

    /// 앞의 셋만 가져온다. 다 있으면 묻지 않는다. 화면에서 사라진 결과의 그림은 치운다.
    func fill(_ makes: [Glance.Made], by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }) async {
        let missing = makes.prefix(3).compactMap(\.picture).filter { file($0) == nil }
        if !missing.isEmpty, let hand = try? errand() {
            for path in missing { await get(path, by: hand) }
        }
        trim(keeping: Set(makes.compactMap(\.picture).map(place)))
    }

    /// 그림 하나. 이미 있으면 그것을 준다.
    @discardableResult
    public func get(_ path: String, by errand: Errand) async -> URL? {
        if let known = file(path) { return known }
        guard let media = Media(path), let data = try? await within(.seconds(8), { try await errand.data(media) }), let small = Self.shrink(data) else { return nil }
        let file = place(path)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        guard (try? small.write(to: file, options: Kept.options)) != nil else { return nil }
        return file
    }

    #if DEBUG
    /// 갤러리가 지어낸 그림을 둔다.
    func put(_ data: Data, at path: String) {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? data.write(to: place(path))
    }
    #endif

    private func trim(keeping wanted: Set<URL>) {
        let names = Set(wanted.map(\.lastPathComponent))
        let all = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? []
        for file in all where !names.contains(file.lastPathComponent) { try? FileManager.default.removeItem(at: file) }
    }

    /// 다 펼치지 않고 작은 것만 만든다. 확장이 쓸 수 있는 메모리는 30MB 안팎이다.
    private static func shrink(_ data: Data) -> Data? {
        CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary).flatMap { shrink($0, to: side) }
    }

    static func shrink(_ source: CGImageSource, to side: Int) -> Data? {
        let how: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side, kCGImageSourceShouldCacheImmediately: false,
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary) else { return nil }
        let out = NSMutableData()
        guard let file = CGImageDestinationCreateWithData(out, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(file, image, [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
        return CGImageDestinationFinalize(file) ? out as Data : nil
    }
}
