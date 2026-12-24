import Foundation

/// 도는 고리의 지금.
nonisolated struct Turning: Sendable {
    /// 앞머리부터 차례로. 고리의 끝 방울은 꼬리물기에는 없다.
    var drops: [Int] = []
    /// 꼬리물기로 시작했는지와, 지금 꼬리물기인지(넘어가는 중이면 향하는 쪽).
    var startedAsChain = false, isChain = false
    var way = 1.0
    var time = 0.0
    /// 다 펴진 만큼(0~1)과 이제껏 가장 많이 편 만큼.
    var opened = 0.0, widest = 0.0
    /// 고리에서 꼬리물기로 넘어온 초.
    var over = 0.0
    /// 붙었다 떨어지는 물결이 지금 몇 번째 쌍에 있는지.
    var beat = 0.0
    /// 같은 각도로 돈 시간과, 그 각도로 머물 시간.
    var held = 0.0, stay = 0.0
    /// 보는 각도. 다른 각도로 돌아가는 동안에는 앞의 것이 남아 있다.
    var looks: [(look: Look, since: Double, length: Double)] = []
    /// 고리가 놓인 면 위의 한 축과, 거기서 잰 앞머리의 각도.
    var axis = SIMD3<Double>(1, 0, 0), angle = 0.0
    var speed = 0.0, width = 1.0, size = 1.0

    /// 한 걸음 돌린다. 면이 기울면 축도 함께 기운다. 면 위에 직각으로 놓인 두 축을 준다.
    mutating func advance() -> (SIMD3<Double>, SIMD3<Double>) {
        let look = looks[looks.count - 1].look, dt = Tuning.dt
        speed += (look.speed(at: time) - speed) * dt / 0.55
        width += (look.width - width) * dt / 0.8
        size += (look.size - size) * dt / 0.8
        angle += way * speed * dt
        let n = facing()
        axis -= n * (axis * n).sum()
        axis /= (axis * axis).sum().squareRoot()
        return (axis, [n.y * axis.z - n.z * axis.y, n.z * axis.x - n.x * axis.z, n.x * axis.y - n.y * axis.x])
    }

    /// 면의 수직 방향.
    private func facing() -> SIMD3<Double> {
        looks.dropFirst().reduce(looks[0].look.facing(at: time)) { from, next in
            let to = next.look.facing(at: time), u = (time - next.since) / next.length
            return u < 1 ? from.turned(toward: to, u.eased) : to
        }
    }

    /// 다른 각도로 length 초에 걸쳐 돌아간다.
    mutating func swing(to look: Look, over length: Double) {
        if let last = looks.last, time - last.since >= last.length { looks.removeFirst(looks.count - 1) }
        looks.append((look, time, length))
        held = 0
    }
}

/// 고리를 보는 각도 하나. 면의 수직 방향 하나로 두어야 도는 도중에 바뀌어도 방울이 헛돌지 않는다.
nonisolated struct Look: Sendable {
    /// 정면, 비스듬히, 위에서, 바퀴처럼, 천천히 돌아가며.
    enum View: CaseIterable, Sendable { case front, slant, above, wheel, wander }

    let view: View, isChain: Bool, way: Double
    /// 왼쪽·오른쪽, 위·아래, 그리고 나올 때마다 조금씩 다른 만큼.
    let side: Double, lift: Double, lean: Double, much: Double, from: Double, strand: Double

    init(_ view: View, isChain: Bool, way: Double, _ dice: inout Dice) {
        (self.view, self.isChain, self.way) = (view, isChain, way)
        side = dice.side()
        lift = dice.roll() < 0.72 ? 1 : -1
        lean = dice.between(-0.32, 0.32)
        much = dice.between(0.92, 1.06)
        from = dice.between(0, 2 * .pi)
        strand = dice.between(0, 9)
    }

    /// 기운 만큼과 기운 쪽.
    private func tilt(at t: Double) -> (dip: Double, roll: Double) {
        switch view {
        case .front: (0.35, from)
        case .slant: (isChain ? 0.60 : 0.66, side * (lean - 0.40))
        case .above where isChain: (0.92 + 0.03 * sin(t * 0.6 + strand), side * (lean - 0.14))
        case .above: (1.04 + 0.07 * sin(t * 1.3), side * (lean * 0.6 - 0.16 + 0.15 * sin(t * 0.9)))
        case .wheel: (isChain ? 0.94 : 1.10, side * (1.79 + lean * 0.8))
        case .wander where isChain: (0.70 + 0.12 * sin(t * 0.4 + strand), from + way * 0.10 * t)
        case .wander: (0.78 + 0.42 * sin(t * 0.8), from + way * 0.5 * t)
        }
    }
    func facing(at t: Double) -> SIMD3<Double> {
        let (dip, roll) = tilt(at: t), a = dip * lift * (view == .above || view == .wheel ? 1 : much)
        return [-sin(roll) * sin(a), cos(roll) * sin(a), cos(a)]
    }

    /// 도는 빠르기, 고리의 너비와 방울 크기의 배.
    func speed(at t: Double) -> Double {
        guard !isChain else { return 0.80 }
        return switch view {
        case .front, .slant: 0.85
        case .above: 1.55
        case .wheel: 1.35
        case .wander: 1.15 + 0.5 * cos(tilt(at: t).dip)
        }
    }
    var width: Double { isChain ? 1 : view == .above ? 1.12 : view == .wheel ? 1.06 : 1 }
    var size: Double { isChain ? 1 : view == .above || view == .wheel ? 0.86 : view == .wander ? 0.92 : 1 }
}

/// 아직 나오지 않은 각도와 바로 앞에 나온 각도들.
nonisolated struct Looks: Sendable {
    private var left: [Look.View] = [], last: Look.View?, recent: [SIMD3<Double>] = []

    /// 다섯을 다 돌기 전에는 되풀이하지 않는다. 같은 갈래라도 여러 번 뽑아 앞의 두 각도와 가장 다른 것을 고른다.
    mutating func draw(isChain: Bool, way: Double, at time: Double, _ dice: inout Dice) -> Look {
        if left.isEmpty {
            left = Look.View.allCases
            for i in stride(from: left.count - 1, to: 0, by: -1) { left.swapAt(i, dice.pick(i + 1)) }
            if left.last == last { left.swapAt(0, left.count - 1) }
        }
        let view = left.removeLast()
        last = view
        var best = Look(view, isChain: isChain, way: way, &dice), most = strangeness(best, time)
        for _ in 1..<10 where most < 1 {
            let next = Look(view, isChain: isChain, way: way, &dice), new = strangeness(next, time)
            if new > most { (best, most) = (next, new) }
        }
        recent = [best.facing(at: time)] + recent.prefix(1)
        return best
    }
    /// 앞의 두 각도와 다른 만큼. 1 이면 넉넉하다.
    private func strangeness(_ look: Look, _ time: Double) -> Double {
        let way = look.facing(at: time)
        return zip(recent, [0.75, 0.45]).reduce(1) { min($0, way.angle(to: $1.0) / $1.1) }
    }
}

nonisolated extension SIMD3<Double> {
    func angle(to other: Self) -> Double { acos((self * other).sum().held(-1, 1)) }
    /// 길이 1 인 방향을 u 만큼 돌린다.
    func turned(toward other: Self, _ u: Double) -> Self {
        let w = angle(to: other)
        return w < 1e-3 ? other : self * (sin((1 - u) * w) / sin(w)) + other * (sin(u * w) / sin(w))
    }
}
