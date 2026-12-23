import CoreGraphics
import Testing

/// 사진 두 장을 점으로 견준다.
enum Pixels {
    /// 눈에 띄게 다른 점의 수.
    static func different(_ a: CGImage, _ b: CGImage, _ size: CGSize) throws -> Int {
        let one = try grey(a, size), two = try grey(b, size)
        #expect(two.contains { $0 < 90 } && two.contains { $0 > 165 }, "아무것도 그려지지 않았다")
        return zip(one, two).count { abs(Int($0) - Int($1)) > 60 }
    }

    /// 한 점이 한 바이트인 회색 그림.
    private static func grey(_ image: CGImage, _ size: CGSize) throws -> [UInt8] {
        let wide = Int(size.width), tall = Int(size.height)
        var bytes = [UInt8](repeating: 0, count: wide * tall)
        let g = try #require(CGContext(data: &bytes, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0))
        g.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
        return bytes
    }
}
