import CoreGraphics
import Metal
import Testing
@testable import PlopWater

/// 화면에 올리지 않고 그려 본다.
@Suite(.enabled(if: MTLCreateSystemDefaultDevice() != nil))
struct DrawingTests {
    @Test func the_scene_fits_the_room_the_shader_reads() {
        #expect(MemoryLayout<WaterScene>.size == 704 && MemoryLayout<WaterTile>.stride == 12)
    }

    @Test(arguments: [false, true])
    func water_is_drawn_where_it_is_and_nowhere_else(isDark: Bool) throws {
        let renderer = try #require(WaterRenderer())
        var scene = WaterScene(size: Point(300, 300), pixels: 2, isDark: isDark)
        scene.add(Point(150, 150), radius: 57, join: 14)
        let page = try Page(#require(renderer.picture(of: scene)))
        #expect(page.wide == 600 && page.tall == 600)
        #expect(page.alpha(300, 192) > 20, "위쪽 테두리가 보이지 않는다")
        for corner in [(4, 4), (595, 4), (4, 595)] { #expect(page.alpha(corner.0, corner.1) == 0) }
    }

    @Test func nothing_is_drawn_when_the_drop_is_away() throws {
        let renderer = try #require(WaterRenderer())
        var scene = WaterScene(size: Point(100, 100), pixels: 2, isDark: false)
        scene.take(Mind(seed: 1))
        #expect(try Page(#require(renderer.picture(of: scene))).isEmpty)
    }

    @Test(arguments: [6, 9, 18, 56], [false, true])
    func a_small_drop_is_not_cut_off_by_its_picture(radius: Double, isDark: Bool) throws {
        let page = try Page(#require(DropPrints().image(radius: radius, isDark: isDark, scale: 3)))
        #expect(!page.isEmpty)
        for i in 0..<page.wide { #expect(page.alpha(i, 0) + page.alpha(i, page.tall - 1) + page.alpha(0, i) + page.alpha(page.wide - 1, i) <= 2, "가장자리 \(i)") }
    }
}

/// 그림의 점들.
private struct Page {
    let wide: Int, tall: Int, bytes: [UInt8]

    init(_ image: CGImage) {
        (wide, tall) = (image.width, image.height)
        var bytes = [UInt8](repeating: 0, count: wide * tall)
        let page = CGContext(data: &bytes, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(),
                             bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue)
        page?.draw(image, in: CGRect(x: 0, y: 0, width: wide, height: tall))
        self.bytes = bytes
    }
    var isEmpty: Bool { bytes.allSatisfy { $0 == 0 } }
    func alpha(_ x: Int, _ y: Int) -> Int { Int(bytes[y * wide + x]) }
}
