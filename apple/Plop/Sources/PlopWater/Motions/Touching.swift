import Foundation

/// 갈라진 방울 하나의 나들이.
nonisolated struct Stroll: Sendable {
    var kin: Int, amount: Double
    /// 가는 방향과 거리, 머무는 동안 도는 만큼.
    var way: Double, far: Double, swirl: Double
    var late: Double, stay: Double
}

/// 만질 때. 처음 만지면 작은 방울이 하나나 둘 갈라졌다가 돌아오고, 나와 있을 때 또 만지면 곧장 돌아오며 몸이 출렁인다.
nonisolated extension Engine {
    /// 갈라지는 모양: 나란히, 양옆으로, 하나씩 차례로.
    enum Spread: Sendable { case side, around, late }

    /// 만진 자리 반대쪽으로 갈라진다. 셋 넘게는 갈라지지 않는다.
    mutating func burst(_ c: inout Cursor, _ spread: Spread, _ count: Int) -> Bool {
        if c.once() {
            let way = (touched.length > 0.1 ? (-touched).angle : dice.between(0, 2 * .pi)) + dice.between(-0.3, 0.3)
            let force = dice.between(0.85, 1.2)
            plop(touched.x * 0.8, touched.y * 0.8, 7 * force, 0.18)
            kick(-1.8 * force, way)
            push(cos(way) * 28 * force, sin(way) * 28 * force)
            scatter(spread, count, dice.between(0.036, 0.050) * (count > 1 ? 1.75 : 1), way)
        }
        let kin = kins
        if c.holding(while: isStrolling(kin), atMost: 5) != nil { return false }
        return settles(&c, 1.1)
    }
    private func isStrolling(_ kin: Int) -> Bool {
        func isOne(_ side: Side) -> Bool { if case .stroll(let stroll) = side.move { stroll.kin == kin } else { false } }
        return sides.contains(where: isOne) || nextSides.contains(where: isOne)
    }

    private mutating func scatter(_ spread: Spread, _ count: Int, _ total: Double, _ way: Double) {
        kins += 1
        let turn = dice.side(), gap = dice.between(0.80, 1.05), swirl = turn * dice.between(0.16, 0.28)
        let first = dice.between(0.55, 1), second = count > 1 ? dice.between(0.55, 1) : 0
        let all = first * first + second * second, left = stage.rest * (1 - total).squareRoot()
        for i in 0..<count {
            let size = i == 0 ? first : second, amount = size * size / all * total, radius = stage.rest * amount.squareRoot()
            let n = Double(i), middle = n - Double(count - 1) / 2
            let (off, late): (Double, Double) = switch spread {
            case .side: (turn * middle * gap, 0)
            case .around: (turn * (i == 1 ? 1 : -1) * (0.55 + gap), 0.03 * n)
            case .late: (turn * middle * gap * 1.15, 0.15 * n)
            }
            let g = way + off + dice.between(-0.11, 0.11), stay = dice.between(0.32, 0.44) + n * dice.between(0.18, 0.26)
            let far = room(g, radius, left + radius * 1.6 + 5 + stage.rest * (0.15 + 0.17 * dice.roll()))
            also(.stroll(Stroll(kin: kins, amount: amount, way: g, far: far, swirl: swirl, late: late, stay: stay)))
        }
    }

    mutating func walk(_ c: inout Cursor, _ stroll: Stroll) -> Bool {
        if c.waits(stroll.late) { return false }
        let drop = c.note(leave(stroll))
        if let (u, _) = c.during(stroll.stay) {   // 멈춰 있지 않고 천천히 돌며 머문다.
            if !self[drop].isReturning { self[drop].go(center + Point(angle: stroll.way + stroll.swirl * u) * stroll.far) }
            return false
        }
        if c.once(), !self[drop].isReturning { self[drop].comeHome(0.9) }
        return isIn(&c, drop, atMost: 3)
    }
    private mutating func leave(_ stroll: Stroll) -> Int {
        let g = Point(angle: stroll.way), from = stage.rest * 0.50
        let to = center + g * stroll.far
        return send(stroll.amount, from: body.at + g * from, now: stroll.amount * 0.35, speed: g * (stroll.far - from) * 7.4, flow: 20, jolt: 0.75) {
            $0.kin = stroll.kin
            $0.go(to, pull: 62, drag: 14.5)
        }
    }

    /// 그 반지름의 방울이 그쪽으로 갈 때 벽을 넘지 않는 거리.
    private func room(_ way: Double, _ radius: Double, _ far: Double) -> Double {
        let g = Point(angle: way), walls = stage.walls
        var far = far
        if g.x < 0 { far = min(far, (center.x - walls.left - 6 - radius) / -g.x) }
        if g.x > 0 { far = min(far, (walls.right - 6 - radius - center.x) / g.x) }
        if g.y < 0 { far = min(far, (center.y - walls.top - 10 - radius) / -g.y) }
        if g.y > 0 { far = min(far, (walls.bottom - 10 - radius - center.y) / g.y) }
        return far
    }

    /// 빈 곳을 톡: 그쪽으로 작은 방울 하나가 다녀온다.
    mutating func visit(_ place: Point) {
        let off = place - center, way = off.angle, g = Point(angle: way), radius = stage.rest * dice.between(0.12, 0.18)
        let amount = (radius / stage.rest) * (radius / stage.rest), from = stage.rest * 0.72
        let far = max(stage.rest * 1.35, room(way, radius, min(off.length * dice.between(0.85, 1), stage.rest * 1.9)))
        kick(1.5, way)
        push(g.x * 62, g.y * 62)
        let to = center + g * far
        let drop = send(amount, from: body.at + g * from, now: amount * 0.4, speed: g * (far - from) * 7, flow: 18, jolt: 0.8) {
            $0.go(to, pull: 52, drag: 13.5)
        }
        also(.callBack(drop, after: dice.between(0.40, 0.70)))
    }
    mutating func callBack(_ c: inout Cursor, _ drop: Int, _ after: Double) -> Bool {
        if c.waits(after) { return false }
        if !self[drop].isReturning { self[drop].comeHome(0.95) }
        return true
    }

    /// 갈라진 방울이 나와 있을 때 또 만지면 곧장 돌아온다.
    mutating func regroup() {
        for i in drops.indices where drops[i].isOurs {
            drops[i].isHurried = true
            if !drops[i].isReturning { drops[i].comeHome() }
        }
    }
    /// 일하느라 방울이 여럿 나와 있을 때 만지면: 만진 자리에서 퍼졌다가 제 길로 돌아온다.
    mutating func ruffle(_ at: Point) {
        let from = body.at + at * stage.rest
        for i in drops.indices where drops[i].isOurs {
            let off = drops[i].at - from, far = max(off.length, 1e-9)
            drops[i].speed += off / far * 210 * exp(-far / (stage.rest * 2.2))
            drops[i].kick(3.2 * dice.side(), off.angle)
        }
        kick(-1.6)
        press(at.x, at.y, 8, 0.13)
    }

    // MARK: 또 만졌을 때의 출렁임

    mutating func touchRipple(_ c: inout Cursor) -> Bool {
        if c.once() {
            plop(touched.x * 0.8, touched.y * 0.8, 13, 0.17)
            kick(-1.5, touched.angle)
            kickTip(0.7, touched.angle)
            push(-touched.x * 16, -touched.y * 16)
        }
        return settles(&c, 1.7)
    }

    mutating func touchTickle(_ c: inout Cursor) -> Bool {
        for i in 0..<4 {
            if c.once() {
                let f = 1 - Double(i) * 0.20, side = i % 2 == 1 ? 1.0 : -1
                kick(2.8 * f * side, .pi / 4)
                kickTip(-0.7 * f * side, 2.4)
                push(dice.between(-8, 8) * f, -26 * f)
                if i % 2 == 0 { press(dice.between(-0.4, 0.4), dice.between(-0.4, 0.4), 3 * f, 0.2) }
            }
            if c.waits(0.175) { return false }
        }
        return settles(&c, 1.5)
    }

    mutating func touchBounce(_ c: inout Cursor) -> Bool {
        if c.once() {
            kick(-5.2, touched.angle)
            kickTip(-2.0, touched.angle)
            push(-touched.x * 96, -touched.y * 96)
            plop(touched.x * 0.8, touched.y * 0.8, 8.5, 0.2)
        }
        return settles(&c, 1.9)
    }

    mutating func touchSpread(_ c: inout Cursor) -> Bool {
        if c.once() { kick(-0.9, touched.angle) }
        if let (u, t) = c.during(1.35) {
            let b = (u / 0.12).eased * pow(1 - u, 0.8), at = touched * 0.85 * (1 - u)
            press(at.x, at.y, 0.36 * b * sin(t * 2 * .pi * 5), 0.24 + 0.10 * u)
            stretch(0.11 * min(1, u * 2.4) * b * sin(t * 2 * .pi * 3.1), 0.8)
            return false
        }
        if c.once() { kick(0.7) }
        return settles(&c, 1.5)
    }
}
