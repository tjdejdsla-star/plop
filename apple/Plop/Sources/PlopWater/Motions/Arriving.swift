import Foundation

/// 나타날 때. 떨어지는 둘은 위에서 내려올 하늘이 있는 화면(아이폰)에서만 쓴다.
nonisolated extension Engine {
    /// 보이고 있었으면 먼저 사그라든다.
    private mutating func vanish(_ c: inout Cursor) -> Bool {
        let wasSeen = c.note(body.isHidden || body.radius < 1 ? 0.0 : 1.0) == 1
        if wasSeen, let (u, _) = c.during(0.20) { wish.size *= 1 - u.eased; return false }
        if c.once() { body.isHidden = true }
        return !wasSeen || !c.waits(0.55)
    }

    /// 한 점으로 맺혔다가 제자리에서 차오른다.
    mutating func arriveSwell(_ c: inout Cursor) -> Bool {
        guard vanish(&c) else { return false }
        let drop = c.note(send(0.012, from: center, speed: .zero, flow: 7) { $0.isGuest = true })
        if let (_, t) = c.during(0.55) { self[drop].goal = 0.010 + 0.006 * sin(t * 9); return false }
        if c.once() { self[drop].goal = 0.006 }
        if c.waits(0.12) { return false }
        if c.once() {
            body.at = center
            body.isHidden = false
            body.growth = 95
            kick(1.5)
            push(0, 24)
            self[drop].comeHome()
        }
        return settles(&c, 2.2)
    }

    /// 위에서 똑 떨어진다.
    mutating func arriveDrop(_ c: inout Cursor) -> Bool {
        guard vanish(&c) else { return false }
        let top = stage.sky - 20, drop = c.note(send(0.05, from: Point(center.x, top), now: 0.05, speed: .zero) { $0.isGuest = true })
        if let (u, _) = c.during(0.60) { fall(drop, from: top, u * u); return false }
        if c.once() { land(drop, 170); kick(-5.4) }
        if c.waits(0.10) { return false }
        if c.once() { plop(0, -0.3, 8, 0.3) }
        return settles(&c, 2.2)
    }

    /// 처마 끝에 매달려 불어나다가 똑 떨어진다.
    mutating func arriveEaves(_ c: inout Cursor) -> Bool {
        guard vanish(&c) else { return false }
        let top = stage.sky - 16
        let drop = c.note(send(0.062, from: Point(center.x, top), now: 0.004, speed: .zero, flow: 2.6) { $0.isGuest = true })
        if let (u, t) = c.during(1.15) {
            self[drop].strain = 0.26 * ((u - 0.62) / 0.38).strained
            self[drop].go(Point(center.x, top + 2 + stage.rest * 0.46 * u.strained + 1.2 * sin(t * 5) * u), pull: 260, drag: 24)
            return false
        }
        if c.once() { self[drop].strain = 0; self[drop].kick(-4) }
        let from = c.note(self[drop].at.y)
        if let (u, _) = c.during(0.50) { fall(drop, from: from, u * u * 0.86 + u * 0.14); return false }
        if c.once() { land(drop, 165); kick(-5) }
        if c.waits(0.08) { return false }
        if c.once() { plop(0, -0.3, 7.5, 0.28) }
        return settles(&c, 2.2)
    }

    private mutating func fall(_ drop: Int, from y: Double, _ part: Double) {
        self[drop].go(Point(center.x, part.between(y, center.y)), pull: 1500, drag: 74)
    }
    /// 떨어진 방울이 그대로 큰 물방울이 된다.
    private mutating func land(_ id: Int, _ growth: Double) {
        let drop = self[id]
        feel(.land, 0.8, drop.at, drop.radius)
        body.at = drop.at
        body.speed = Point(0, drop.speed.y * 0.42)
        body.isHidden = false
        body.radius = drop.radius
        body.growth = growth
        remove(id)
        also(.flatten)
    }
}
