import ImageIO
import SwiftUI

/// 그림을 가져와 작게 풀고 기억해 두는 곳. 앱이 바이트를 주는 길만 알려 준다.
/// `.environment(\.photos, Photos { id in try? await link.bytes(id) })`
public actor Photos {
    private let load: @Sendable (String) async -> Data?
    private let kept: NSCache<NSString, Kept>
    private var working: [String: Task<CGImage?, Never>] = [:]
    /// 그림마다 마지막으로 푼 크기. 다른 크기를 푸는 동안 이것을 먼저 보인다.
    private var sizes: [String: Int] = [:]

    /// room 은 풀어 둔 그림이 차지해도 되는 크기(MB).
    public init(room: Int = 96, load: @escaping @Sendable (String) async -> Data?) {
        self.load = load
        kept = NSCache()
        kept.totalCostLimit = room * 1_048_576
    }

    /// 긴 변이 pixels 를 넘지 않게 풀어 준다. 같은 그림을 여러 곳에서 불러도 한 번만 푼다.
    public func image(_ id: String, pixels: Int) async -> CGImage? {
        let key = "\(pixels) \(id)"
        if let found = kept.object(forKey: key as NSString) { return found.image }
        if let task = working[key] { return await task.value }
        let load = load
        let task = Task { () -> CGImage? in
            guard let data = await load(id) else { return nil }
            return await Self.decode(data, pixels: pixels)
        }
        working[key] = task
        let image = await task.value
        working[key] = nil
        if let image {
            kept.setObject(Kept(image), forKey: key as NSString, cost: image.bytesPerRow * image.height)
            sizes[id] = pixels
        }
        return image
    }

    /// 크기가 달라도 이미 풀어 둔 것. 새로 가져오지 않는다.
    public func ready(_ id: String) -> CGImage? {
        sizes[id].flatMap { kept.object(forKey: "\($0) \(id)" as NSString)?.image }
    }

    /// 큰 그림을 다 풀지 않고 필요한 크기로 바로 읽는다.
    @concurrent private static func decode(_ data: Data, pixels: Int) async -> CGImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary) else {
            return nil
        }
        return CGImageSourceCreateThumbnailAtIndex(source, 0, [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: pixels,
        ] as CFDictionary)
    }

    private final class Kept {
        let image: CGImage
        init(_ image: CGImage) { self.image = image }
    }
}

private nonisolated let empty = Photos { _ in nil }

public extension EnvironmentValues {
    /// 그림을 가져오는 길. 주지 않으면 모든 그림이 빈 자리로 남는다.
    @Entry var photos = empty
}
