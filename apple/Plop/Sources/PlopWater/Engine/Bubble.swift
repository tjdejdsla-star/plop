import Foundation

/// 답이 담기는 물방울 말풍선. 방울로 앉은 자리에서 네모로 퍼지고, 거둘 때는 구슬로 모이며 큰 물방울에게 끌려간다.
nonisolated struct Bubble: Sendable {
    private typealias T = Tuning.Bubble

    /// 글이 놓인 왼쪽 위와 크기.
    struct Plot: Sendable, Equatable { var at = Point.zero, size = Point.zero }
    /// 다 모인 구슬. 큰 물방울이 그 자리, 그 빠르기 그대로 이어받는다.
    struct Bead: Sendable { let at: Point, radius: Double, speed: Point }
    private struct Closing: Sendable { let from: Point, isHurried: Bool; var time = 0.0, pull = Point.zero }

    /// 글의 자리. 화면이 움직이면 물도 따라간다.
    var plot: Plot
    private(set) var size: Point
    /// 1 이면 방울, 0 이면 다 누운 물.
    private(set) var roundness = 1.0
    /// 퍼지기 시작한 뒤 지난 시간.
    private(set) var age = 0.0
    private var growth = Point.zero, isSpread = false, inked = 0.0
    private let least: Double
    private var closing: Closing?

    init(_ plot: Plot, bead: Double) {
        self.plot = plot
        size = Point(repeating: 2 * bead)
        least = 4 * bead * bead
    }

    /// 처음부터 다 누워 있는 물. 움직임을 줄인 화면에서 쓴다.
    init(lying plot: Plot) {
        self.init(plot, bead: 0)
        size = full
        (roundness, age, isSpread, inked) = (0, 9, true, 1)
    }

    /// 말풍선이 될 방울의 반지름. 낮은 말풍선에서는 그 높이를 넘지 않는다.
    static func bead(for plot: Plot, rest: Double, _ dice: inout Dice) -> Double {
        let full = plot.size.y + 2 * T.margin.y
        return (rest * dice.between(T.bead.0, T.bead.1)).held(T.beadLeast, max(T.beadLeast, full / 2 - 3))
    }
    /// 방울이 앉을 자리: 말풍선의 왼쪽 끝.
    static func mouth(of plot: Plot, radius: Double) -> Point {
        plot.at - T.margin + radius + Point(0, sunk(plot.size.y + 2 * T.margin.y, 2 * radius))
    }
    private static func sunk(_ full: Double, _ height: Double) -> Double { max(0, full - height) * min(T.lie, T.lieMost / max(1, full)) }

    /// 물의 가운데.
    var center: Point {
        let base = plot.at - T.margin + size / 2
        if let closing { return base + closing.pull }
        guard !isSpread else { return base }
        return base + Point(0, Self.sunk(full.y, size.y) * (1 - ((fit - T.raised.from) / T.raised.over).eased))
    }
    /// 글이 보이는 정도.
    var ink: Double {
        guard let closing else { return 1 - pow(1 - inked, 1.7) }
        return closing.isHurried ? 0 : 1 - (closing.time / T.inkGone).eased
    }
    var isClosing: Bool { closing != nil }
    /// 다 퍼지고 글도 다 떠올랐다.
    var isOpen: Bool { closing == nil && inked == 1 }

    /// 글이 보일 수 있는 넓이. 물의 테두리 안이다.
    var room: Point { pointwiseMax(.zero, size - 2 * T.margin) }

    private var full: Point { plot.size + 2 * T.margin }
    private var fit: Double { min(size.x / full.x, size.y / full.y) }
    /// 방울 때보다 얼마나 넓어졌나(0~1).
    private func spread(from least: Double, to most: Point) -> Double { ((size.x * size.y - least) / max(most.x * most.y - least, 1)).capped }

    /// 한 걸음 퍼진다. 지나치지 않는 용수철의 답을 그대로 써서, 도중에 글이 늘어도 지금 빠르기에서 이어 간다.
    mutating func step() {
        age += Tuning.dt
        let time = age / T.slow, isOpening = time < T.opening
        let dt = isOpening ? Tuning.dt / T.slow : Tuning.dt, rate = isOpening ? T.open : T.follow
        let off = size - full, run = growth + rate * off, keep = Point(exp(-rate.x * dt), exp(-rate.y * dt))
        size = full + (off + run * dt) * keep
        growth = (growth - rate * run * dt) * keep
        if (size - full).length < 0.05, growth.length < 0.05 { (size, growth) = (full, .zero) }
        roundness = min(roundness, pow(1 - spread(from: least, to: full), T.flatPower) * (1 - ((time - T.flatFrom) / T.flatOver).eased))
        if roundness < 0.004 { roundness = 0 }
        if roundness < T.inkRound, fit >= T.inkAt { isSpread = true }
        if isSpread { inked = min(1, inked + Tuning.dt / T.ink) }
    }

    /// 거두기 시작한다.
    mutating func close(isHurried: Bool) {
        guard closing == nil else { return }
        closing = Closing(from: size, isHurried: isHurried)
        growth = .zero
    }

    /// 한 걸음 모인다. 다 모였으면 그 구슬을 준다.
    mutating func gather(toward body: Body) -> Bead? {
        guard var now = closing else { return nil }
        defer { closing = now }
        age += Tuning.dt
        let dt = now.isHurried ? Tuning.dt : Tuning.dt / T.slow
        now.time += dt
        if now.isHurried { shrink(T.hurry.size, T.hurry.pull, T.hurry.drag, dt, now.from) } else if now.time > T.close.from {
            shrink(T.close.size, T.close.pull, T.close.drag, dt, now.from)
        }
        let base = plot.at - T.margin + size / 2, radius = min(size.x, size.y) / 2
        if now.isHurried {
            let u = (now.time / T.hurry.over).capped
            now.pull = (body.at + Point(0, body.radius / 2) - base) * pow(u, T.hurry.power)
            let isNear = u > 0.2 && (base + now.pull - body.at).length <= body.radius + max(size.x, size.y) / 2 + 1.5
            return isNear || u >= 1 ? Bead(at: base + now.pull, radius: radius, speed: .zero) : nil
        }
        let from = base + Point(0, Self.sunk(now.from.y, size.y)), off = from - body.at, far = max(1, off.length)
        now.pull = from - base + (body.at + off / far * Self.depth(in: body, T.close.size / 2) - from) * Self.suck(now.time)
        let isRound = abs(size.x - size.y) < T.handOver.uneven && max(size.x, size.y) < T.handOver.wide
        guard now.time >= T.handOver.least, isRound || now.time >= T.handOver.most else { return nil }
        return bead(at: base + now.pull, radius.held(T.ball.0, T.ball.1), now.time, body)
    }

    private mutating func shrink(_ goal: Double, _ pull: Double, _ drag: Double, _ dt: Double, _ from: Point) {
        growth += (pull * (goal - size) - drag * growth) * dt
        size = pointwiseMax(Point(8, 8), size + growth * dt)
        roundness = max(roundness, pow(1 - spread(from: goal * goal, to: from), T.closeRound))
    }

    /// 끌려온 곡선에서의 빠르기를 그대로 물려준다.
    private func bead(at place: Point, _ radius: Double, _ time: Double, _ body: Body) -> Bead {
        let off = place - body.at, far = max(1, off.length), depth = Self.depth(in: body, radius)
        let done = Self.suck(time), slope = (Self.suck(time + 0.004) - Self.suck(time - 0.004)) / 0.008
        let start = max(far, (far - depth * done) / (1 - done))
        return Bead(at: place, radius: radius, speed: -off / far * max(0, (start - depth) * slope / T.slow))
    }
    /// 구슬이 다 스민 자리: 큰 물방울의 가운데에서 이만큼.
    private static func depth(in body: Body, _ radius: Double) -> Double { max(0, body.radius - radius * T.melted - T.melt) }
    private static func suck(_ time: Double) -> Double { pow(((time - T.close.from) / T.suckOver).capped, T.suckPower).eased }
}
