import Foundation

/// 맡길 때: 쓴 말이 한 방울로 맺혀 올라와 큰 물방울에 들어온다.
nonisolated extension Engine {
    /// 글 칸에서 방울을 맺어 올린다. 글자를 모아 이미 만든 방울(letter)이 있으면 그것을 그대로 이어받는다.
    private mutating func lift(_ c: inout Cursor, _ amount: Double = 0.10) -> Int? {
        let isGiven = c.note(letter == nil ? 0 : 1) == 1, drop = c.note(isGiven ? takeLetter() : dew(amount))
        guard !isGiven else { return drop }
        if let (u, _) = c.during(0.30) { self[drop].strain = 0.16 * u.hump; return nil }
        if c.once() { self[drop].strain = 0 }
        return drop
    }
    private mutating func dew(_ amount: Double) -> Int {
        let above = Point(stage.field.x, stage.fieldTop - 14)
        return send(amount, from: stage.field, now: 0.002, speed: .zero, flow: 11) {
            $0.isGuest = true
            $0.go(above, pull: 150, drag: 15)
        }
    }
    private mutating func takeLetter() -> Int {
        let given = letter ?? (stage.field, 0), amount = given.radius * given.radius / (stage.rest * stage.rest)
        letter = nil
        return send(amount.held(0.05, 0.16), from: given.at, now: amount, speed: .zero, flow: 6) {
            $0.isGuest = true
            $0.go(given.at, pull: 150, drag: 15)
        }
    }

    /// 들어올 때까지 기다린다. 들어왔으면 참.
    mutating func isIn(_ c: inout Cursor, _ drop: Int, atMost most: Double = 2.5) -> Bool {
        c.holding(while: isOut(drop), atMost: most) == nil
    }
    private mutating func call(_ drop: Int, brisk: Double = 1, jolt: Double) {
        self[drop].comeHome(brisk)
        self[drop].jolt = jolt
    }
    /// 큰 물방울 바로 아래, 살갗이 닿는 자리.
    private func under(_ drop: Int, x: Double, gap: Double) -> Point {
        Point(center.x + x, center.y + body.radius + self[drop].radius + gap)
    }

    /// 곧장 쏙.
    mutating func sendStraight(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c) else { return false }
        if c.once() { call(drop, jolt: 1.15) }
        return isIn(&c, drop) && settles(&c, 1.7)
    }

    /// 망설이다 쏙: 앞까지 와서 한 걸음 물러났다 들어온다.
    mutating func sendShy(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c) else { return false }
        if c.once() { self[drop].go(under(drop, x: 8, gap: -1), pull: 95, drag: 16) }
        if c.waits(0.52) { return false }
        if let (u, _) = c.during(0.46) {
            self[drop].go(under(drop, x: 15, gap: 34 * u.eased), pull: 130, drag: 17)
            return false
        }
        if c.once() { call(drop, brisk: 1.2, jolt: 1.25) }
        return isIn(&c, drop) && settles(&c, 1.7)
    }

    /// 마중 나가기: 큰 물방울이 먼저 몸을 내민다.
    mutating func sendMeet(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c) else { return false }
        if c.once() { self[drop].go(center + Point(4, stage.rest * 2.0), pull: 90, drag: 14) }
        if let (u, _) = c.during(0.40) {
            lean(0.06 * u.strained, .pi / 2)
            wish.offset.y += 22 * u.strained
            return false
        }
        if c.once() { call(drop, brisk: 0.92, jolt: 1) }
        if let t = c.holding(while: isOut(drop), atMost: 1.5) { wish.offset.y += 22 * (1 - (t / 0.5).eased); return false }
        if let (u, _) = c.during(0.8) {
            wish.offset.y -= 9 * u.hump
            wish.size += 0.035 * u.hump
            return false
        }
        return settles(&c, 1.1)
    }

    /// 스르르 스며들기.
    mutating func sendSoak(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c) else { return false }
        if c.once() { call(drop, brisk: 0.66, jolt: 0.3) }
        if let t = c.holding(while: isOut(drop), atMost: 3) { wish.offset.y += 4 * (t / 1.2).hump; return false }
        if let (u, _) = c.during(1.2) {
            let b = pow(u, 0.7).hump
            wish.size += 0.055 * b
            wish.depth -= 10 * b
            return false
        }
        return settles(&c, 0.9)
    }

    /// 휘어 들어오기.
    mutating func sendCurve(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c) else { return false }
        if c.once() {
            call(drop, brisk: 1.1, jolt: 1.2)
            also(.sway(drop, by: dice.side() * stage.rest * 4.6, over: 0.42))
        }
        return isIn(&c, drop) && settles(&c, 1.7)
    }

    /// 쭈욱 빨려들기: 서로 길어지다 들어오고, 물결이 아래에서 위로 지나간다.
    mutating func sendDraw(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c, 0.11) else { return false }
        if c.once() { self[drop].go(center + Point(6, stage.rest * 2.2), pull: 80, drag: 13) }
        if c.waits(0.22) { return false }
        if let (u, _) = c.during(0.34) {
            let e = u.strained
            self[drop].strain = 0.12 * e
            lean(0.06 * e, .pi / 2)
            wish.offset.y += 8 * e
            self[drop].go(center + Point(3, stage.rest * (2.2 + 0.05 * e)), pull: 240, drag: 24)
            return false
        }
        if c.once() { call(drop, brisk: 1.15, jolt: 1.3) }
        guard isIn(&c, drop) else { return false }
        for i in 0..<3 {
            if c.once() { press(0, 0.45 - 0.45 * Double(i), 4.8, 0.24) }
            if c.waits(0.085) { return false }
        }
        return settles(&c, 1.7)
    }

    /// 꿀꺽하고 꾸벅.
    mutating func sendGulp(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c) else { return false }
        if c.once() { call(drop, jolt: 1) }
        guard isIn(&c, drop) else { return false }
        if let (u, _) = c.during(0.34) {
            tip(0.04 * cos(u * .pi) * (u * 0.8 + 0.1).hump)
            wish.size += 0.035 * u.hump
            return false
        }
        if c.once() { press(0, -0.3, 2.8, 0.3) }
        if c.waits(0.16) { return false }
        return nod(&c, 1, 0.95) && settles(&c, 1.2)
    }

    /// 살갗을 맞대고 지그시 눌렀다가 합쳐진다.
    mutating func sendKiss(_ c: inout Cursor) -> Bool {
        guard let drop = lift(&c, 0.12) else { return false }
        if c.once() {
            self[drop].isSkinOnly = true
            self[drop].go(under(drop, x: 3, gap: 1), pull: 70, drag: 12)
        }
        if c.waits(0.44) { return false }
        if let (u, _) = c.during(0.30) {
            let e = u.strained
            self[drop].strain = -0.13 * e
            self[drop].go(under(drop, x: 3, gap: -2 - (3 + self[drop].radius * 0.14) * e), pull: 240, drag: 24)
            stretch(-0.05 * e)
            wish.offset.y -= 3 * e
            return false
        }
        if c.once() {
            self[drop].isSkinOnly = false
            self[drop].strain = 0
            self[drop].kick(2.2)
            call(drop, brisk: 0.9, jolt: 1.8)
        }
        return isIn(&c, drop) && settles(&c, 1.9)
    }
}
