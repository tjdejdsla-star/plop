import Foundation

/// 떨어져 나온 방울.
nonisolated struct Drop: Sendable, Identifiable {
    let id: Int
    var at: Point, speed = Point.zero
    /// 화면 속이 양수.
    var depth = 0.0, sinking = 0.0
    /// 물의 양과 바라는 양. 큰 물방울의 넓이가 1.
    var amount = 0.0, goal: Double
    /// 물이 차고 빠지는 빠르기.
    var flow = 9.0
    var radius = 0.0
    /// 가려는 자리와 그리로 당기는 용수철.
    var target: Point, targetDepth = 0.0, pull = 150.0, drag = 19.0
    var shape = SIMD4<Double>.zero, wobble = SIMD4<Double>.zero
    private(set) var swell = 1.0

    /// 큰 물방울의 물에서 덜어 낸 것.
    var isOurs = true
    /// 밖에서 온 물. 큰 물방울이 그만큼 줄지 않는다.
    var isGuest = false
    /// 앞뒤로 도는 방울: 앞으로 올수록 크게 보인다.
    var isOrbiting = false
    /// 살갗만 닿고 아직 섞이지 않는다.
    var isSkinOnly = false
    /// 위아래로 늘어난 만큼(몸짓이 정한다).
    var strain = 0.0
    /// 되튐과 끄는 힘의 배. 1 보다 작으면 잔잔하다.
    var calm = 1.0
    /// 큰 물방울에 들어올 때 주는 충격의 배.
    var jolt = 1.0
    /// 함께 갈라진 갈래의 번호(0 은 없음). 갈래끼리는 붙지 않는다.
    var kin = 0
    /// 지나간 자리에 막 남아 바닥에 붙어 있다: 끌려오지 않고, 끊길 때까지 뒤끝이 길게 끌린다.
    var isPinned = false
    /// 지나온 길을 밟아 돌아오는 중이면 그 길의 몇 번째인지.
    var track: Int?
    /// 가서 앉을 줄과, 거기 앉았는지.
    var row: Int?, isSeated = false

    /// 돌아오는 중인지, 그 빠르기의 배, 돌아온 지 얼마나 됐는지.
    private(set) var isReturning = false
    var brisk = 1.0, isHurried = false, returned = 0.0, hasBumped = false
    /// 큰 물방울에 이어져 빨려 드는 중.
    var sip: Sip?
    var neck = Neck()

    init(id: Int, at: Point, goal: Double) { self.id = id; self.at = at; target = at; self.goal = goal }

    mutating func go(_ to: Point, depth: Double = 0) { target = to; targetDepth = depth }
    mutating func go(_ to: Point, depth: Double = 0, pull: Double, drag: Double) {
        go(to, depth: depth)
        self.pull = pull
        self.drag = drag
    }
    mutating func put(_ to: Point) { at = to; depth = 0; go(to) }
    mutating func comeHome(_ brisk: Double = 1) { isReturning = true; isPinned = false; self.brisk = brisk }
    mutating func kick(_ a: Double, _ g: Double = .pi / 2) { wobble += Self.stretched(a, Point(angle: g)) }

    /// 겉면을 바라는 모양으로 한 걸음 떨게 한다.
    mutating func quiver(to wish: SIMD4<Double>, rate: Double, ring: Double) {
        wobble += (rate * rate * (wish - shape) - 2 * ring * rate * wobble) * Tuning.dt
        shape = (shape + wobble * Tuning.dt).resisted(from: Tuning.Drop.shape.0, to: Tuning.Drop.shape.1)
        swell = Shape.swell(SIMD8(lowHalf: shape, highHalf: .zero))
    }
    /// 동그랗게 가라앉힌다.
    mutating func round(_ keep: Double) {
        shape *= keep
        wobble *= keep
        swell = Shape.swell(SIMD8(lowHalf: shape, highHalf: .zero))
    }
    /// 작은 방울은 화면 위에서만 늘어난다.
    static func stretched(_ a: Double, _ way: Point) -> SIMD4<Double> { Shape.stretched(a, way.x, way.y, 0).lowHalf }

    /// 그쪽 겉면까지의 거리. 방향은 길이 1.
    func reach(_ x: Double, _ y: Double, _ z: Double = 0) -> Double {
        let d = shape[0] * (x * x - y * y) + shape[1] * 2 * x * y + shape[2] * 1.5 * (z * z - 0.3333)
        return radius / max(1 - Tuning.Shape.give * d, 0.2).squareRoot() * swell
    }

    /// 큰 물방울이나 옆 방울과 이어진 목.
    struct Neck: Sendable {
        /// 두 겉면을 잇는 폭. 아직 셈하지 않았으면 nil.
        var width: Double?
        var isJoined = false
        /// 가늘어진 채 버틴 시간.
        var thinning = 0.0
        var hasTouched = false
        /// 당기는 세기와 방향.
        var tug = 0.0, way = Point.zero
    }

    /// 빨려 드는 방울 하나의 사정.
    struct Sip: Sendable {
        var time = 0.0
        /// 큰 물방울 가운데까지의 거리, 다가오는 빠르기와 그 바탕.
        var far: Double, speed: Double, base: Double
        /// 처음 틈, 이어지는 틈, 마중 나가기 시작하는 틈.
        let start: Double, link: Double, greet: Double
        /// 들어오는 방향과 도는 빠르기.
        var angle: Double, spin: Double
        /// 이어진 뒤 들어간 만큼(0~1).
        var inside = 0.0
        let radius: Double, amount: Double, width: Double
    }
}
