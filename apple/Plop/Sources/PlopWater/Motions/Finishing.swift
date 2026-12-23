import Foundation

/// 끝났을 때: 일 방울이 줄에서 떨어져 돌아와 안긴다.
nonisolated extension Engine {
    /// 끝난 일의 방울을 줄에서 떼어 낸다. 돌아갈 채비를 마치면 그 번호. 줄이 없으면 0.
    private mutating func fetch(_ c: inout Cursor, jolt: Double) -> Int? {
        let drop = c.note(unseat(jolt))
        if let (u, _) = c.during(0.20) { self[drop].strain = -0.22 * u.hump; return nil }
        if c.once() { self[drop].strain = 0 }
        return drop
    }
    private mutating func unseat(_ jolt: Double) -> Int {
        let row = finishedRow ?? rows.count - 1
        guard rows.indices.contains(row) else { return 0 }
        if let old = rows[row].drop { self[old].goal = 0; self[old].amount = 0 }
        return send(0.05, from: rows[row].at, now: rowAmount, speed: .zero, flow: 5, jolt: jolt) {
            $0.isGuest = true
            $0.kick(4)
        }
    }
    private mutating func comeIn(_ c: inout Cursor, _ drop: Int, brisk: Double = 0.9) -> Bool {
        if c.once() { self[drop].comeHome(brisk) }
        return isIn(&c, drop)
    }

    /// 안기기: 받아 안고 한 번 크게 부푼다.
    mutating func hug(_ c: inout Cursor) -> Bool {
        guard let drop = fetch(&c, jolt: 2), comeIn(&c, drop) else { return false }
        return swell(&c, 1.5, 0.06, rise: 7, near: 10) && settles(&c, 1.1)
    }

    /// 안기고 꾸벅.
    mutating func hugNod(_ c: inout Cursor) -> Bool {
        guard let drop = fetch(&c, jolt: 1.6), comeIn(&c, drop) else { return false }
        if c.waits(0.34) { return false }
        return nod(&c, 1.05) && settles(&c, 1.4)
    }

    /// 꼭 안아 주기: 마중 나가 안고, 부푼 채 가르랑거린다.
    mutating func hugTight(_ c: inout Cursor) -> Bool {
        guard let drop = fetch(&c, jolt: 1) else { return false }
        if c.once() { self[drop].go(center + Point(-stage.rest * 0.5, stage.rest * 1.5), pull: 46, drag: 9) }
        if let (u, _) = c.during(0.44) {
            lean(0.06 * u.strained, 1.9)
            wish.offset.y += 17 * u.strained
            return false
        }
        guard comeIn(&c, drop, brisk: 0.85) else { return false }
        if let (u, t) = c.during(1.8) {
            let b = u.lingering(in: 0.18, out: 0.66)
            wish.size += 0.075 * b
            wish.depth -= 20 * b
            wish.thickness = 1 + 0.6 * b
            press(0, 0.2, 0.22 * b * sin(t * 2 * .pi * 4.5), 0.36)
            return false
        }
        if c.once() { kick(1.5); kickDeep(0.8) }
        return settles(&c, 1.3)
    }

    /// 콕 찍고 안기기: 살갗을 콕 찌르고 물러났다가 들어온다.
    mutating func hugPeck(_ c: inout Cursor) -> Bool {
        guard let drop = fetch(&c, jolt: 1.7) else { return false }
        if c.once() { self[drop].isSkinOnly = true; peckAt(drop, 1.03) }
        if c.waits(0.46) { return false }
        if c.once() {
            plop(-0.36, 0.72, 5.5, 0.16)
            push(5, -24)
            kick(-0.9, -1.1)
            self[drop].kick(-4)
            peckAt(drop, 1.46)
        }
        if c.waits(0.36) { return false }
        if c.once() { self[drop].isSkinOnly = false }
        guard comeIn(&c, drop, brisk: 0.95) else { return false }
        return swell(&c, 1.1, 0.055, rise: 6, near: 0) && settles(&c, 1.1)
    }
    private mutating func peckAt(_ drop: Int, _ far: Double) {
        self[drop].go(center + Point(-stage.rest * 0.42, (body.radius * 0.90 + self[drop].radius) * far), pull: 95, drag: 14)
    }

    /// 말랑 박수: 짝, 짝, 짝.
    mutating func hugClap(_ c: inout Cursor) -> Bool {
        guard let drop = fetch(&c, jolt: 1.3), comeIn(&c, drop) else { return false }
        if c.waits(0.26) { return false }
        for i in 0..<3 {
            let a = i < 2 ? 1 : 0.7
            if c.once() { kick(2.7 * a); push(0, -30 * a); wish.thickness = 1.2 }
            if c.waits(0.30) { return false }
        }
        return settles(&c, 1.6)
    }
}
