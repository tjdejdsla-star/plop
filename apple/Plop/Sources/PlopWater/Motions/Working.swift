import Foundation

/// 생각하는 중, 일하는 중: 여섯 방울이 고리로 느리게 돈다.
nonisolated extension Engine {
    /// 고리의 여섯. 크기는 들쭉날쭉하되 꼬리로 갈수록 작다. 뒤의 값은 앞 방울에서 떨어진 각도(크기에 맞춰 틈이 고르게).
    private static let ring: [(size: Double, behind: Double)] = {
        let sizes = [0.345, 0.27, 0.315, 0.215, 0.255, 0.165]
        var behind = 0.0
        return sizes.indices.map { i in
            if i > 0 { behind += (sizes[i - 1] + sizes[i]) / 0.88 + 0.23 }
            return (sizes[i], behind)
        }
    }()

    /// 앞에서부터 한 번에 한 쌍만 천천히 붙었다 떨어지며 돈다. isWorking 이 거짓이 되면 스스로 한 덩이로 모인다.
    mutating func chase(_ c: inout Cursor) -> Bool {
        let from = c.note(dice.between(0, 2 * .pi)), turn = c.note(dice.side()), view = c.note(nextView())
        let first = c.note(startRing())
        if let t = c.looping(while: isWorking, atLeast: ringLeast) {
            turnRing(first, at: t, open: min(1, t / 1.15), from: from, turn: turn, view: view, isGrowing: true)
            return false
        }
        // 다 펴지기 전에 그쳐도 편 만큼에서 이어 모인다.
        let before = c.lasted, lasted = c.note(before), top = min(1, lasted / 1.15)
        let length = c.note((isRushed ? 0.55 : 0.95) * (0.35 + 0.65 * top))
        if let (u, t) = c.during(length) {
            turnRing(first, at: lasted + t, open: top * (1 - 0.999 * u), from: from, turn: turn, view: view, isGrowing: false)
            return false
        }
        if c.once() {
            for i in Self.ring.indices {
                self[first + i].hasBumped = i > 0
                self[first + i].jolt = 0.35
                self[first + i].comeHome(1.15)
            }
        }
        return gather(&c) && settles(&c, 0.9)
    }

    /// 보는 각도: 정면, 비스듬히, 위에서, 바퀴처럼, 천천히 돌아가며. 바로 앞에 나온 각도는 다시 나오지 않는다.
    private mutating func nextView() -> Int {
        let pick = dice.pick(ringView < 0 ? 5 : 4)
        ringView = ringView >= 0 && pick >= ringView ? pick + 1 : pick
        return ringView
    }

    private mutating func startRing() -> Int {
        let first = nextID
        for part in Self.ring {
            send(part.size * part.size, from: body.at, flow: 8) { $0.isOrbiting = true; $0.calm = 0.3 }
        }
        return first
    }

    private mutating func turnRing(_ first: Int, at t: Double, open: Double, from: Double, turn: Double, view: Int, isGrowing: Bool) {
        let (dip, roll) = tilt(view, t, from, turn)
        wish.share = 1 - ((open - 0.10) / 0.70).eased
        let beat = (t / 1.30).truncatingRemainder(dividingBy: 6.4)
        var ahead = 0.0
        for (i, part) in Self.ring.enumerated() {
            let n = Double(i), off = abs(beat - n)
            let pull = i < 5 ? 0.19 * (0.5 + 0.5 * cos(.pi * min(1, min(off, 6.4 - off) / 1.05))) : 0
            let out = ((open - 0.035 * n) / 0.79).eased
            let a = from + turn * (0.80 * t - part.behind + ahead - pull + 0.03 * sin(1.05 * t + n * 1.9))
            let far = (0.90 + 0.03 * sin(0.8 * t + n * 1.3)) * stage.rest * out
            ahead = pull
            // 기울인 고리를 화면에 비춘다. 앞으로 올수록 조금 바깥에 보인다.
            let flat = sin(a) * cos(dip), deep = sin(a) * sin(dip) * far, near = far * (1 - deep / Tuning.Drop.depth)
            let place = center + Point(cos(a) * cos(roll) - flat * sin(roll), cos(a) * sin(roll) + flat * cos(roll)) * near
            if isGrowing { self[first + i].goal = part.size * out * part.size * out }   // 모일 때는 크기를 줄이지 않는다.
            self[first + i].go(place, depth: deep, pull: 110, drag: 18)
        }
    }

    private func tilt(_ view: Int, _ t: Double, _ from: Double, _ turn: Double) -> (dip: Double, roll: Double) {
        switch view {
        case 1: (0.50, -0.45)
        case 2: (0.68 + 0.03 * sin(t * 0.6), -0.14)
        case 3: (0.62, 1.7)
        case 4: (0.52 + 0.10 * sin(t * 0.4), from + 0.10 * t * turn)
        default: (0.12, 0)
        }
    }
}
