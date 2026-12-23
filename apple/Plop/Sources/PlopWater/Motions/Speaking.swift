import Foundation

/// 말풍선이 될 방울이 나오는 모습.
nonisolated struct Speech: Sendable {
    /// 쑥 흘러나와서, 매달렸다 똑, 휘어서.
    enum Kind: CaseIterable, Sendable { case flow, hang, curve }
    let kind: Kind
    /// 아래로 얼마나 기울여 나오는지(0~1)와 휘는 쪽.
    let droop: Double, side: Double
}

/// 말풍선을 내보내고 거두어들인다.
nonisolated extension Engine {
    /// 말풍선이 모인 구슬이 들어오는 모습: 쏙, 느긋이 흔들리며, 휘어서, 마중 나가서.
    enum Return: CaseIterable, Sendable { case plain, wobbly, curved, greeted }

    /// 몸에서 한 방울이 흘러나와 mouth 에 앉는다. 앉으면 `.poured` 로 알린다.
    mutating func speak(_ kind: Speech.Kind) {
        kick(1.6)
        push(0, -30)
        also(.speak(Speech(kind: kind, droop: dice.between(0.35, 0.75), side: dice.side())))
    }

    mutating func speak(_ c: inout Cursor, _ speech: Speech) -> Bool {
        let radius = c.note(mouth.radius), amount = radius * radius / (stage.rest * stage.rest)
        // 곧장 가리키지 않고 조금 더 아래로 흘러나온 뒤 제자리로 휘어 간다.
        let way = c.note(speech.droop.between((mouth.at - body.at).angle, .pi / 2))
        func outside(_ gap: Double) -> Point { body.at + Point(angle: way) * (body.radius + radius + gap) }
        let drop: Int
        if speech.kind == .hang {   // 매달려 늘어지다 제 무게로 떨어진다.
            guard let made = pour(&c, amount, over: 0.48, reach: 0.30, to: outside(1), pull: 90) else { return false }
            drop = made
            if let (u, _) = c.during(0.24) {
                self[drop].strain = 0.18 * u.strained
                self[drop].go(outside(1 + 7 * u * u))
                lean(0.07 * (1 - u), way)
                return false
            }
            if c.once() { self[drop].strain = 0 }
        } else {
            guard let made = pour(&c, amount, over: 0.34, reach: 0.27, to: outside(5)) else { return false }
            drop = made
            if c.waits(0.10) { return false }
        }
        guard glide(&c, drop, bend: speech.kind == .curve ? speech.side * stage.rest * 0.34 : 0) else { return false }
        news.append(.poured(drop: drop))
        return true
    }

    /// 떨어져 나온 빠르기를 그대로 이어받아 mouth 에 가만히 앉는다. bend 는 옆으로 부풀려 가는 만큼.
    private mutating func glide(_ c: inout Cursor, _ drop: Int, bend: Double) -> Bool {
        let from = Point(c.note(self[drop].at.x), c.note(self[drop].at.y))
        let speed = Point(c.note(self[drop].speed.x), c.note(self[drop].speed.y))
        let length = c.note((0.26 + (mouth.at - from).length / 700).held(0.32, 0.52))
        let amount = mouth.radius * mouth.radius / (stage.rest * stage.rest)
        if let (u, _) = c.during(length) {
            let v = 1 - u, rest = (1 + 2 * u) * v * v, run = u * v * v * length, w = u * v
            let arc = Point(bend * 16 * w * w, 0), turn = Point(bend * 32 * w * (1 - 2 * u) / length, 0)
            self[drop].goal = amount
            self[drop].flow = 12
            self[drop].put(from * rest + speed * run + mouth.at * (1 - rest) + arc)
            self[drop].pull = 0
            self[drop].drag = 0
            self[drop].speed = (from - mouth.at) * (-6 * u * v / length) + speed * (v * (1 - 3 * u)) + turn
            if u > 0.7 { self[drop].round(1 - Tuning.dt * 26) }   // 앉을 때는 동그랗게.
            return false
        }
        if c.once() {
            self[drop].put(mouth.at)
            self[drop].speed = .zero
            self[drop].pull = 900
            self[drop].drag = 60
            self[drop].amount = amount
            self[drop].goal = amount
            self[drop].radius = mouth.radius
            self[drop].round(0)
        }
        return true
    }

    /// 말풍선이 모인 구슬을 그 자리, 그 빠르기 그대로 이어받아 들인다.
    @discardableResult
    mutating func take(_ kind: Return, from place: Point, radius: Double, speed: Point, jolt: Double) -> Int {
        let brisk = switch kind { case .wobbly: 0.82; case .curved: 1.08; case .plain, .greeted: 1.0 }
        let drop = receive(place, radius: radius, speed: speed, brisk: brisk, jolt: jolt)
        switch kind {
        case .wobbly: also(.sway(drop, by: dice.side() * stage.rest * 1.4, over: 0.36))
        case .curved: also(.sway(drop, by: dice.side() * stage.rest * 4.2, over: 0.36))
        case .greeted: also(.greet((place - center).angle))
        case .plain: break
        }
        return drop
    }

    mutating func inhale(_ c: inout Cursor) -> Bool {
        guard let (u, _) = c.during(0.59) else { return true }
        let back = (u * 2.2).hump, near = ((u - 0.24) / 0.76).hump
        wish.offset.y += stage.rest * (0.09 * near * near - 0.034 * back * back)
        return false
    }

    mutating func greet(_ c: inout Cursor, _ way: Double) -> Bool {
        if let (u, _) = c.during(0.30) {
            lean(0.06 * u.strained, way)
            wish.offset += Point(angle: way) * 15 * u.strained
            return false
        }
        guard let (u, _) = c.during(0.45) else { return true }
        wish.offset += Point(angle: way) * 15 * (1 - u.eased)
        return false
    }
}
