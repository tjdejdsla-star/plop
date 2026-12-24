import Foundation

/// 앱을 새로 켤 때의 한 장면. 방울 하나가 떨어져 여섯으로 튀고, 고리로 모여 표식이 된 뒤 도로 한 방울이 되어 첫 화면의 큰 물방울 자리로 간다.
/// 때를 주면 그때의 모습을 준다. 길이는 고리의 단위, y 는 위로 커진다.
nonisolated struct Plunge: Sendable {
    /// long 은 way 쪽으로 길어진 만큼.
    struct Bead: Sendable { var at = Point.zero, radius = 0.0, long = 0.0, way = 0.0 }
    /// 바닥의 물에서 방울까지 끌려 올라간 물줄기.
    struct Jet: Sendable { var foot = Point.zero, knee = Point.zero, tip = Point.zero, wide = 0.0, thin = 0.0 }
    /// 큰 방울의 속이 가운데부터 맑아진 만큼.
    struct Clearing: Sendable { var part = 0.0, rim = 1.0, light = 1.0 }

    private(set) var beads: [Bead] = [], jets: [Jet] = [], drop = Bead()
    /// 바닥에 퍼진 물의 반너비와 반높이.
    private(set) var pool = Point.zero
    /// 바닥 아래는 보이지 않는다. 한 방울로 모인 뒤에는 바닥이 없다.
    private(set) var isGrounded = true
    /// 표식에서 붙어 있는 두 쌍이 이어진 만큼.
    private(set) var join = 0.0
    /// 큰 방울이 바닥의 물에, 튄 방울이 물에 섞이는 폭.
    private(set) var soak = 0.1, melt = 0.015
    private(set) var clearing = Clearing()
    /// 0 은 바닥을 거의 옆에서, 1 은 표식을 보는 자리에서.
    private var eye = 0.0

    // MARK: 때

    static let hit = 0.51, land = hit + 0.012, stand = hit + 0.702, word = hit + 0.422, turn = hit + 1.202
    /// 첫 화면으로 넘어가는 데 드는 시간과, 그 가운데 방울이 맑아지기 시작하는 때.
    static let leaving = 0.76, clears = 0.44

    /// 떨어져 표식이 되기까지. sky 는 가운데에서 화면 맨 위까지.
    init(at time: Double, sky: Double) {
        let since = time - Self.hit
        guard since >= 0 else {
            fall((time - 0.05) / 0.46, sky)
            return
        }
        eye = Self.smooth((since - 0.082) / 0.62)
        join = ((time - Self.stand) / 0.3).eased
        sink(since / 0.04)
        spread(since)
        melt = ((since - 0.032) / 0.04).eased.between(0.04, 0.015)
        for i in Self.tosses.indices { throwBead(i, since) }
    }

    private mutating func fall(_ part: Double, _ sky: Double) {
        guard part > 0 else { return }
        let sway = 0.12 * cos(2 * .pi * 3.2 * part) * exp(-3.1 * part)
        drop = Bead(at: Point(0, Self.size + (sky + 0.15) * (1 - part * part)), radius: Self.size, long: -sway - 0.05 * part * part)
    }

    /// 멈추지 않고 바닥으로 들어간다.
    private mutating func sink(_ part: Double) {
        soak = part.eased.between(0.22, 0.1)
        guard part < 1 else { return }
        drop = Bead(at: Point(0, Self.size * (1 - 2.3 * (1 - pow(1 - part, 1.7)))), radius: Self.size * part.between(1, 0.88), long: part.eased.between(-0.05, 0.2))
    }

    /// 단숨에 얇게 퍼졌다가, 물줄기가 내려앉으면 가라앉는다.
    private mutating func spread(_ since: Double) {
        let wide = Self.reach(ofPool: since)
        pool = Point(wide * ((since - 0.09) / 0.045).eased.between(1, 0.6), wide * 0.153 * pow(1 - ((since - 0.06) / 0.075).eased, 1.3))
        if pool.y < 0.015 { pool = .zero }
    }

    private mutating func throwBead(_ i: Int, _ since: Double) {
        let toss = Self.tosses[i], after = since - 0.012 - toss.late
        guard after > 0 else { return beads.append(Bead()) }
        let turned = Self.turned(since), spot = spot(i, after, turned)
        let size = 1 + (spot.size - 1) * eye.between(0.4, 1)
        var bead = Bead(at: spot.at, radius: Ring.beads[i].radius * size * eye.between(0.5, 1))
        bead.radius *= ((after - 0.012) / 0.04).eased.between(0.17, 1) * ((after - 0.006) / 0.006).eased
        bead.way = .pi / 2
        let hold = after < toss.snap ? 1 : 1 - ((after - toss.snap) / 0.04).eased
        if let jet = jet(i, to: bead.at, size, after, since, turned, hold: hold * (1 - ((since - 0.074) / 0.016).eased)) {
            jets.append(jet)
            bead.way = (bead.at - jet.foot).angle
        }
        bead.long = Self.wobble(after, toss)
        if after > toss.stop { bead.way = Ring.lean * eye }
        beads.append(bead)
        if i % 2 == 1 { spray(i, after - toss.snap, since, size) }
    }

    /// 줄기에 매달린 동안은 길쭉하고, 끊기면 출렁이다 둥글어지고, 고리에 받칠 때 한 번 눌린다.
    private static func wobble(_ after: Double, _ toss: Toss) -> Double {
        if after < toss.snap { return 0.12 * ((after - 0.01) / 0.03).eased }
        if after > toss.stop { let t = after - toss.stop; return 0.1 * sin(2 * .pi * t / 0.09) * exp(-t / 0.05) }
        let t = after - toss.snap
        return 0.12 * cos(2 * .pi * t / 0.05) * exp(-t / 0.05)
    }

    private func spot(_ i: Int, _ after: Double, _ turned: Double) -> (at: Point, size: Double) {
        let toss = Self.tosses[i]
        let spot = Ring.spot(i, turned: turned, far: Self.reach(after, toss.push, from: toss.rim), high: toss.height(after), eye: eye)
        return (spot.at - Ring.middle * eye, spot.size)
    }

    /// 밑은 곧게 서고 끝은 바깥으로 눕는다. 방울 바로 아래가 가늘어지다 끊기면 끝이 뭉치며 줄기를 타고 내려앉는다.
    private func jet(_ i: Int, to bead: Point, _ size: Double, _ after: Double, _ since: Double, _ turned: Double, hold: Double) -> Jet? {
        guard hold > 0.02, pool != .zero else { return nil }
        let foot = Ring.spot(i, turned: turned, far: Self.edge * pool.x / Ring.wide, eye: eye).at - Ring.middle * eye
        let way = bead - foot, far = way.length
        guard far > 0.03 else { return nil }
        let up = way / far + Point(0, 0.6), knee = foot + up / up.length * far / 2
        let first = foot + (knee - foot) * hold, second = knee + (bead - knee) * hold
        let snap = Self.tosses[i].snap
        let neck = after < snap ? ((after - snap + 0.03) / 0.03).eased.between(1, 0.6) : ((after - snap) / 0.03).eased.between(0.6, 1.5)
        let depth = (pool.y / 0.04).capped, end = (hold / 0.25).eased
        return Jet(foot: foot, knee: first, tip: first + (second - first) * hold,
                   wide: 0.095 * size * (after / 0.02).eased.between(0.5, 1) * depth * end.between(0.7, 1),
                   thin: 0.028 * size * neck * (hold / 0.12).eased * depth.between(0.5, 1))
    }

    /// 끊긴 줄기의 끝에서 떨어져 나와 잠깐 나는 잔방울.
    private mutating func spray(_ i: Int, _ time: Double, _ since: Double, _ size: Double) {
        guard time > 0, time < 0.13 else { return }
        let snap = Self.tosses[i].snap, turned = Self.turned(since - time)
        let from = spot(i, snap, turned).at, speed = (from - spot(i, snap - 0.004, turned).at) / 0.004 * Self.tosses[i].spray
        beads.append(Bead(at: from * 0.86 + speed * time - Point(0, Self.pull * time * time / 2), radius: 0.045 * size * (time / 0.02).eased * (1 - ((time - 0.06) / 0.07).eased)))
    }

    // MARK: 첫 화면으로

    /// 앞선 방울부터 하나씩 감겨 들어가 한 방울이 되고, 그 방울이 goal 로 가며 radius 까지 커져 가운데부터 맑아진다.
    init(leaving time: Double, to goal: Point, radius: Double) {
        (eye, isGrounded, melt) = (1, false, 0.13)
        join = 1 - (time * 9).capped
        let turned = Self.turned(Self.turn - Self.hit), hub = Point.zero - Ring.middle, go = Self.smooth((time - 0.16) / 0.32), last = Double(Ring.beads.count - 1)
        var filled = 0.0
        for i in Ring.beads.indices {
            let part = ((time - (last - Double(i)) * 0.026) / 0.2).capped, far = 1 - part * part * (1.5 - part / 2), left = (far / 0.34).capped
            let spot = Ring.spot(i, turned: turned + 0.42 * pow(part, 1.5), far: far, eye: 1)
            // 늦게 드는 방울은 이미 떠난 큰 방울을 따라간다
            let at = spot.at + hub + (goal - hub) * go * part * part
            beads.append(Bead(at: at, radius: Ring.beads[i].radius * (1 + (spot.size - 1) * (far * 1.5).capped) * pow(left, 1.1)))
            filled += 1 - left.eased
        }
        drop = Bead(at: hub + (goal - hub) * go, radius: go.between(0.44 * cbrt(filled / (last + 1)), radius))
        let clear = ((time - Self.clears) / 0.24).capped
        clearing = Clearing(part: (clear / 0.55).eased, rim: radius * clear.eased.between(1, 0.045), light: 1 - ((time - Self.leaving + 0.14) / 0.14).eased)
        if drop.radius < 0.02 { drop = Bead() }
    }

    // MARK: 던져진 방울

    /// 떨어지는 방울의 크기, 물줄기가 솟는 자리, 끌어당기는 힘.
    private static let size = 0.36, edge = 0.86, pull = 118.0

    /// 방울마다 떠나는 때, 바깥으로 가는 빠르기, 줄기에서 끊기는 때와 높이가 조금씩 다르다.
    private struct Toss: Sendable {
        let late: Double, push: Double, snap: Double, spray: Double, rim: Double
        /// 고리에 받치는 때.
        let stop: Double
        private let speed: Double, floor: Double, ease: Double

        init(_ dice: inout Dice) {
            (late, push, snap, spray) = (dice.between(0, 0.008), dice.between(0.88, 1.12), dice.between(0.034, 0.045), dice.between(0.2, 0.45))
            rim = Plunge.edge * Plunge.reach(ofPool: 0.012 + late) / Ring.wide
            let top = 1.7 * dice.between(0.82, 1.18) - 0.3, rise = (2 * top / Plunge.pull).squareRoot()
            speed = Plunge.pull * rise
            stop = rise * (1 + 0.6.squareRoot())
            floor = 0.4 * top + 0.3
            ease = Plunge.pull * (stop - rise) / floor
        }

        /// 던져진 물체처럼 솟았다 떨어지고, 고리에 가까워지면 그 빠르기 그대로 받아 부드럽게 멈춘다.
        func height(_ t: Double) -> Double {
            t < stop ? speed * t - Plunge.pull * t * t / 2 + 0.3 * (1 - exp(-t / 0.012)) : floor * exp(-ease * (t - stop))
        }
    }
    private static let tosses: [Toss] = {
        var dice = Dice(seed: 41)
        return Ring.beads.map { _ in Toss(&dice) }
    }()

    /// 바닥에 퍼진 물의 반너비. 처음에 거의 다 퍼진다.
    private static func reach(ofPool since: Double) -> Double {
        (1 - exp(-since / 0.03)).between(0.3, 1.12) + 0.1 * ((since - 0.07) / 0.15).eased
    }
    /// 가운데에서의 거리(고리가 1). 던져진 방울을 고리가 용수철처럼 당겨, 퍼졌다 돌아오며 살짝 지나친다.
    private static func reach(_ t: Double, _ push: Double, from rim: Double) -> Double {
        let off = rim - 1, drag = 0.55 * 8, beat = 8 * (1 - 0.55 * 0.55).squareRoot()
        return 1 + exp(-drag * t) * (off * cos(beat * t) + (12 * push + drag * off) / beat * sin(beat * t) + 0.3 * push * (1 - exp(-t / 0.012)))
    }

    /// 돈 바퀴. 팔을 모으듯 가운데로 당겨질수록 빨리 돌아 반 바퀴에서 거의 멎고, 그 뒤로는 표식처럼 천천히 흐른다.
    private static func turned(_ since: Double) -> Double {
        let at = max(0, since - 0.012) * 240, k = min(Int(at), laps.count - 2), rest = max(0, since - 0.6)
        return laps[k] + (laps[k + 1] - laps[k]) * min(1, at - Double(k)) + rest * rest / (rest + 0.2) / 14
    }
    private static let laps: [Double] = {
        let rim = edge * reach(ofPool: 0.012) / Ring.wide
        var sum = [0.0]
        for k in 0..<480 {
            let t = Double(k) / 240
            sum.append(sum[k] + ((t - 0.06) / 0.16).eased * pow(1 / max(0.5, reach(t, 1, from: rim)), 1.6) * exp(-max(0, t - 0.36) / 0.2))
        }
        return sum.map { 0.5 * ($0 / sum[480] - 1) }
    }()

    /// 앞뒤가 더 부드러운 걸음.
    private static func smooth(_ x: Double) -> Double { let u = x.capped; return u * u * u * (u * (6 * u - 15) + 10) }
}
