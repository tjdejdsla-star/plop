#if os(iOS)
import Foundation
import ImageIO
import PlopData
import UniformTypeIdentifiers
import UIKit

/// 다른 앱이 건넨 것을 받아 담는 바구니. 파일은 메모리에 올리지 않고 디스크에서 디스크로 옮긴다.
final class Basket {
    /// 한 번에 붙일 수 있는 것. 본체가 받는 만큼이다.
    nonisolated static let most = 10
    nonisolated static let movie = 70 << 20
    nonisolated static let other = 20 << 20
    nonisolated static let all = 75 << 20

    private(set) var text: [String] = []
    private(set) var links: [URL] = []
    private(set) var files: [FileOnDisk] = []
    /// 담지 못한 것과 그 까닭.
    private(set) var left: [String] = []
    private let folder = URL.temporaryDirectory.appending(path: "share-\(UUID().uuidString)")

    func take(_ items: [NSExtensionItem]) async {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for provider in items.flatMap({ $0.attachments ?? [] }) { await take(provider) }
        // 글을 고르고 공유하면 첨부 없이 글만 온다
        if text.isEmpty, links.isEmpty, files.isEmpty { text = items.compactMap { $0.attributedContentText?.string }.filter { !$0.isEmpty } }
    }

    func clear() { try? FileManager.default.removeItem(at: folder) }

    private func take(_ provider: NSItemProvider) async {
        if provider.hasItemConformingToTypeIdentifier(UTType.movie.identifier) {
            await file(provider, .movie, most: Self.movie)
        } else if provider.hasItemConformingToTypeIdentifier(UTType.image.identifier) {
            await file(provider, .image, most: Self.other)
        } else if provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) || isFile(provider) {
            await file(provider, .data, most: Self.other)
        } else if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier), let url = await Self.object(provider, URL.self) {
            if !links.contains(url) { links.append(url) }
        } else if let words = await Self.object(provider, String.self), !words.isEmpty {
            // 사파리와 여러 앱은 주소를 글로도 한 번 더 건넨다
            if !text.contains(words), !links.contains(where: { $0.absoluteString == words }) { text.append(words) }
        }
    }

    /// 글과 주소가 아닌데 몸이 있는 것(pdf, 문서, 녹음).
    private func isFile(_ provider: NSItemProvider) -> Bool {
        provider.registeredContentTypes.contains { $0.conforms(to: .data) && !$0.conforms(to: .plainText) && !$0.conforms(to: .url) && !$0.conforms(to: .html) && !$0.conforms(to: .rtf) }
    }

    private func file(_ provider: NSItemProvider, _ want: UTType, most: Int) async {
        let name = provider.suggestedName ?? say("파일")
        guard files.count < Self.most else { return leave(say("한 번에 \(Self.most)개까지 보낼 수 있어요")) }
        let type = provider.registeredContentTypes.first { $0.conforms(to: want) } ?? want
        guard var url = await Self.copy(provider, type, into: folder.appending(path: UUID().uuidString)) else { return leave(say("\(name) 파일을 읽지 못했어요")) }
        var kind = UTType(filenameExtension: url.pathExtension) ?? type
        var called = url.lastPathComponent
        if want == .image, let small = await Self.shrink(url) {
            called = url.deletingPathExtension().lastPathComponent + ".jpg"
            (url, kind) = (small, .jpeg)
        }
        let size = Self.size(url)
        let sum = files.reduce(size) { $0 + Self.size($1.url) }
        guard size <= most else { return leave(want == .movie ? say("영상은 하나에 70MB 까지예요") : say("\(name) 파일은 너무 커요. 하나에 20MB 까지예요")) }
        guard sum <= Self.all else { return leave(say("모두 더해 75MB 까지 보낼 수 있어요")) }
        files.append(FileOnDisk(name: called, type: kind.preferredMIMEType ?? "application/octet-stream", url: url))
    }

    private func leave(_ why: String) { if !left.contains(why) { left.append(why) } }

    private static func size(_ url: URL) -> Int { (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0 }

    // MARK: 건네받기

    /// iOS 가 준 파일은 부름이 끝나면 사라진다. 그 안에서 베낀다.
    private static func copy(_ provider: NSItemProvider, _ type: UTType, into folder: URL) async -> URL? {
        await withCheckedContinuation { go in
            _ = provider.loadFileRepresentation(for: type) { @Sendable url, _, _ in
                guard let url else { return go.resume(returning: nil) }
                let to = folder.appending(path: url.lastPathComponent)
                do {
                    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                    try FileManager.default.copyItem(at: url, to: to)
                    go.resume(returning: to)
                } catch {
                    go.resume(returning: nil)
                }
            }
        }
    }

    private static func object<Value: _ObjectiveCBridgeable & Sendable>(_ provider: NSItemProvider, _ type: Value.Type) async -> Value?
    where Value._ObjectiveCType: NSItemProviderReading {
        await withCheckedContinuation { go in _ = provider.loadObject(ofClass: type) { @Sendable value, _ in go.resume(returning: value) } }
    }

    /// 사진은 긴 변 2048 의 JPEG 로 줄인다. 이미 작거나 움직이는 그림이면 nil.
    @concurrent private nonisolated static func shrink(_ url: URL) async -> URL? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary) else { return nil }
        let type = (CGImageSourceGetType(source) as String?).flatMap { UTType($0) }
        if CGImageSourceGetCount(source) > 1, type == .gif { return nil }
        let isPlain = type == .jpeg || type == .png || type == .webP
        if isPlain, ((try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0) <= 1 << 20 { return nil }
        guard let data = Pictures.shrink(source, to: 2048) else { return nil }
        let to = url.deletingLastPathComponent().appending(path: "small.jpg")
        return (try? data.write(to: to)).map { to }
    }

    /// 미리 보기에 놓을 작은 그림.
    @concurrent nonisolated static func thumb(_ file: FileOnDisk) async -> UIImage? {
        guard file.type.hasPrefix("image/"), let source = CGImageSourceCreateWithURL(file.url as CFURL, nil), let data = Pictures.shrink(source, to: 240) else { return nil }
        return UIImage(data: data)
    }
}
#endif
