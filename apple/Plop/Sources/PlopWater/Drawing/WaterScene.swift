import Foundation

/// 한 장에 그릴 것. 셰이더의 Scene 과 놓인 차례가 똑같다.
nonisolated struct WaterScene: Sendable {
    /// 한 장에 그리는 방울과, 뒤에 비치는 것의 수.
    static let most = 18, glimpses = 12

    struct Ball: Sendable { var place = SIMD4<Float>.zero, bend = SIMD4<Float>.zero }

    var view = SIMD4<Float>.zero, paper = SIMD4<Float>(1, 1, 1, 0), light = SIMD4<Float>.zero
    var tip = SIMD4<Float>.zero, heavy = SIMD4<Float>.zero, touch = SIMD4<Float>.zero
    var bubble = SIMD4<Float>.zero, bubbleLook = SIMD4<Float>.zero
    var balls = InlineArray<18, Ball>(repeating: Ball())

    var count: Int { Int(tip.z) }

    /// size 는 판의 크기(엔진 단위), pixels 는 한 단위의 픽셀 수.
    init(size: Point, pixels: Double, isDark: Bool, paper: SIMD3<Float>? = nil) {
        view = SIMD4(Float(size.x), Float(size.y), Float(pixels), isDark ? 1 : 0)
        self.paper = SIMD4(paper ?? (isDark ? .zero : .one), 0)
    }

    mutating func add(_ at: Point, depth: Double = 0, radius: Double, bend: SIMD4<Double> = .zero, join: Double) {
        guard count < Self.most else { return }
        balls[count] = Ball(place: SIMD4(Float(at.x), Float(at.y), Float(depth), Float(radius)),
                            bend: SIMD4(Float(bend.x), Float(bend.y), Float(bend.z), Float(join)))
        tip.z += 1
    }

    /// 모두 함께 옮긴다.
    mutating func move(by off: Point) {
        let off = SIMD4(Float(off.x), Float(off.y), 0, 0)
        for i in 0..<count { balls[i].place += off }
        touch += off
        bubble += off
    }

    /// 물 전체를 at 으로 모으며 줄인다.
    mutating func shrink(to part: Double, at: Point) {
        let k = Float(part), to = SIMD2(Float(at.x), Float(at.y))
        for i in 0..<count {
            let place = balls[i].place, near = to + (SIMD2(place.x, place.y) - to) * k
            balls[i].place = SIMD4(near.x, near.y, place.z * k, place.w * k)
            balls[i].bend.w = max(0.6, balls[i].bend.w * k)
        }
        if k < 1 { touch.w = 0 }
    }
}

nonisolated extension WaterScene {
    /// 물결이 겉면을 기울이는 정도와, 큰 물방울이 옆과 이어지는 폭.
    private static let ripple: Float = 0.78, join = 14.0

    /// 보이는 것을 모두 옮겨 적는다. tilt 는 기기를 기울인 만큼.
    mutating func take(_ mind: Mind, tilt: SIMD2<Float> = .zero) {
        take(mind.water)
        light.z = tilt.x
        light.w = tilt.y
        if let letters = mind.letters { add(letters.at, radius: letters.radius, join: (0.55 * letters.radius).held(1.2, 15)) }
        if mind.part < 1 { shrink(to: mind.part, at: mind.water.center) }
        guard let now = mind.bubble else { return }
        let mid = now.center, half = now.size / 2
        bubble = SIMD4(Float(mid.x), Float(mid.y), Float(half.x), Float(half.y))
        bubbleLook = SIMD4(Float(now.roundness), Float(now.age), 0, 0)
    }

    /// 지금 물의 모습을 옮겨 적는다.
    mutating func take(_ water: Engine) {
        let body = water.body, shape = body.shape
        add(body.at, depth: body.depth, radius: body.isHidden ? 0 : body.radius * body.swell, bend: shape.long.lowHalf, join: Self.join)
        tip.x = Float(shape.long[3])
        tip.y = Float(shape.long[4])
        heavy = SIMD4(Float(shape.heavy[0]), Float(shape.heavy[1]), Float(shape.heavy[2]), Float(shape.heavy[3]))
        light.x = Float(water.gloss.x)
        light.y = Float(water.gloss.y)
        paper.w = water.ripples.isStill || body.radius < 6 ? 0 : Self.ripple
        if water.hand.dent > 0.01, !body.isHidden { press(water.hand, body) }
        for drop in water.drops where drop.radius > 0 {
            let width = drop.neck.width ?? (0.55 * drop.radius).held(1.2, 15)
            add(drop.at, depth: drop.depth, radius: drop.radius * drop.swell * Self.packed(drop, water.drops), bend: drop.shape, join: width)
        }
    }

    private mutating func press(_ hand: Hand, _ body: Body) {
        let far = hand.touch.length, d = min(0.92, far), to = far > 0 ? hand.touch / far * d : .zero, at = body.at + to * body.radius
        let depth = body.depth - (1 - d * d).squareRoot() * body.radius - 21 + 13 * hand.dent
        touch = SIMD4(Float(at.x), Float(at.y), Float(depth), 20)
    }

    /// 겹쳐 있는 방울들은 물의 양이 줄어 보이지 않게 그만큼 부푼다.
    private static func packed(_ drop: Drop, _ drops: [Drop]) -> Double {
        guard drop.isOurs, drop.radius >= 3 else { return 1 }
        var more = 1.0
        for other in drops where other.id != drop.id && other.isOurs && other.radius > 3 {
            more += (1 - (other.at - drop.at).length / (drop.radius + other.radius)).eased * (other.radius * other.radius) / (drop.radius * drop.radius)
        }
        return min(2.2, more.squareRoot())
    }
}
