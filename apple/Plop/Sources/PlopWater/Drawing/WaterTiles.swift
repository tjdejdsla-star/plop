import Foundation

/// 물이나 그림자가 닿는 칸. 칸마다 셈할 방울만 적어 두어 나머지는 건드리지 않는다. 셰이더의 Tile 과 같다.
nonisolated struct WaterTile: Sendable {
    static let size = 20.0, bubble: UInt32 = 1 << 31
    var at = SIMD2<UInt16>.zero, water: UInt32 = 0, shadow: UInt32 = 0
}

/// 판을 칸으로 나눠 무엇이 닿는지 적는다.
nonisolated struct WaterTiles: Sendable {
    private var columns = 0, rows = 0
    private var visible: [UInt32] = [], near: [UInt32] = [], shadow: [UInt32] = []

    static func room(for size: Point) -> Int { (Int(size.x / WaterTile.size) + 1) * (Int(size.y / WaterTile.size) + 1) }

    /// 닿는 칸을 tiles 에 채우고 그 수를 준다. tiles 는 `room(for:)` 만큼 있어야 한다.
    mutating func lay(_ scene: WaterScene, to tiles: UnsafeMutablePointer<WaterTile>) -> Int {
        reset(Point(Double(scene.view.x), Double(scene.view.y)))
        var largest = 0.0
        for i in 0..<scene.count { largest = max(largest, Double(scene.balls[i].place.w) + max(-Double(scene.balls[i].place.z), 0) * 0.5) }
        for i in 0..<scene.count where scene.balls[i].place.w >= 1.2 { mark(i, scene, largest) }
        if scene.bubble.z > 0 {
            let mid = Point(Double(scene.bubble.x), Double(scene.bubble.y)), half = Point(Double(scene.bubble.z), Double(scene.bubble.w)) + 12
            stamp(WaterTile.bubble, on: \.shadow, at: mid, half: half, radius: .infinity)
        }
        var count = 0
        for i in shadow.indices where shadow[i] | visible[i] != 0 {
            tiles[count] = WaterTile(at: SIMD2(UInt16(i % columns), UInt16(i / columns)), water: visible[i] == 0 ? 0 : near[i], shadow: shadow[i])
            count += 1
        }
        return count
    }

    private mutating func reset(_ size: Point) {
        let wide = Int(size.x / WaterTile.size) + 1, tall = Int(size.y / WaterTile.size) + 1
        if wide == columns, tall == rows {
            for i in visible.indices { visible[i] = 0; near[i] = 0; shadow[i] = 0 }
        } else {
            (columns, rows) = (wide, tall)
            visible = [UInt32](repeating: 0, count: wide * tall)
            near = visible
            shadow = visible
        }
    }

    /// 방울 하나가 보이는 곳, 옆 물의 모양을 바꾸는 곳, 그림자가 드는 곳.
    private mutating func mark(_ i: Int, _ scene: WaterScene, _ largest: Double) {
        let ball = scene.balls[i], bit = UInt32(1) << UInt32(i), at = Point(Double(ball.place.x), Double(ball.place.y)), r = Double(ball.place.w)
        let join = Double(ball.bend.w), high = max(-Double(ball.place.z), -r * 0.4)
        let stretch = Double(abs(ball.bend.x) + abs(ball.bend.y) + abs(ball.bend.z)), tip = i == 0 ? Double(abs(scene.tip.x) + abs(scene.tip.y)) : 0
        let wave = i == 0 ? Double(abs(scene.heavy.x) + abs(scene.heavy.y) + 4 * abs(scene.heavy.z) + 4 * abs(scene.heavy.w)) + tip : 0
        let edge = r * (1 / max(1 - Tuning.Shape.give * (stretch + tip), 0.2).squareRoot() + wave) + join * 0.6 + 2
        let reach = max(edge, r * 1.9 + 6 + join * 1.3)
        stamp(bit, on: \.visible, at: at, half: Point(edge, edge), radius: edge)
        stamp(bit, on: \.near, at: at, half: Point(reach, reach), radius: reach)
        let off = Point(0.20, 0.40) * r + Point(0.22, 0.40) * high + Point(Double(scene.light.z), Double(scene.light.w)) * (0.12 * r)
        let cast = r * (1 + stretch + wave) + join * 0.6 + 8 + max(largest * 0.62, 14)
        stamp(bit, on: \.shadow, at: at + off, half: Point(cast, cast), radius: cast)
    }

    private mutating func stamp(_ bit: UInt32, on layer: WritableKeyPath<Self, [UInt32]>, at mid: Point, half: Point, radius: Double) {
        let size = WaterTile.size, low = (mid - half) / size, high = (mid + half) / size
        guard high.x >= 0, high.y >= 0, low.x < Double(columns), low.y < Double(rows) else { return }
        for y in Int(max(0, low.y))...min(rows - 1, Int(high.y)) {
            for x in Int(max(0, low.x))...min(columns - 1, Int(high.x)) {
                let corner = Point(Double(x), Double(y)) * size, near = pointwiseMin(pointwiseMax(mid, corner), corner + size)
                if (near - mid).length <= radius { self[keyPath: layer][y * columns + x] |= bit }
            }
        }
    }
}
