import CoreGraphics
import Foundation
import Metal

/// 물 뒤에 비치는 글과 단추들. 물이 가까이 올 때 한 번만 그림으로 뜨고, 그 뒤로는 자리만 옮긴다.
struct Sights {
    private struct Sight {
        var frame = CGRect.null
        var picture: (any MTLTexture)?
        var draw: () -> CGImage? = { nil }
    }
    private var all: [UUID: Sight] = [:], order: [UUID] = [], seen: [Glimpse] = []

    mutating func set(_ key: UUID, draw: @escaping () -> CGImage?) {
        if all[key] == nil { order.append(key) }
        all[key, default: Sight()].draw = draw
        all[key]?.picture = nil
    }
    mutating func move(_ key: UUID, to frame: CGRect) {
        if all[key] == nil { order.append(key) }
        // 크기가 바뀌었으면 글이 다시 접힌 것이다.
        if let old = all[key]?.frame, abs(old.width - frame.width) + abs(old.height - frame.height) > 0.5 { all[key]?.picture = nil }
        all[key, default: Sight()].frame = frame
    }
    mutating func remove(_ key: UUID) {
        all[key] = nil
        order.removeAll { $0 == key }
    }

    /// reach 에 걸친 것들. 나중에 놓인 것이 위에 온다. unit 은 한 엔진 단위의 포인트 수.
    mutating func near(_ reach: CGRect, from origin: CGPoint, unit: Double, on device: any MTLDevice) -> [Glimpse] {
        seen.removeAll(keepingCapacity: true)
        for key in order where seen.count < WaterScene.glimpses {
            guard let sight = all[key], sight.frame.intersects(reach) else { continue }
            guard let picture = sight.picture ?? sight.draw().flatMap({ Self.texture($0, device) }) else { continue }
            if sight.picture == nil { all[key]?.picture = picture }
            let at = Point(sight.frame.minX - origin.x, sight.frame.minY - origin.y) / unit, size = Point(sight.frame.width, sight.frame.height) / unit
            seen.append(Glimpse(frame: SIMD4(Float(at.x), Float(at.y), Float(size.x), Float(size.y)), picture: picture))
        }
        return seen
    }

    private static func texture(_ image: CGImage, _ device: any MTLDevice) -> (any MTLTexture)? {
        let form = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: WaterRenderer.pixel, width: image.width, height: image.height, mipmapped: false)
        let order = CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
        guard let texture = device.makeTexture(descriptor: form), let space = CGColorSpace(name: CGColorSpace.sRGB),
              let page = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4, space: space, bitmapInfo: order)
        else { return nil }
        page.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        guard let bytes = page.data else { return nil }
        texture.replace(region: MTLRegionMake2D(0, 0, image.width, image.height), mipmapLevel: 0, withBytes: bytes, bytesPerRow: image.width * 4)
        return texture
    }
}
