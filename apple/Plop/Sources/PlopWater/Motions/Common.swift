import Foundation

/// 여러 몸짓이 함께 쓰는 동작. 모두 다 끝났으면 참을 준다.
/// 박자의 뼈대는 늘 같다: 반대로 조금 모으기 → 버티며 늘어나기 → 툭 놓기 → 크게 한 번, 작게 한두 번.
nonisolated extension Engine {
    /// 끄덕: 무겁게 숙였다가 툭 일어난다.
    mutating func nod(_ c: inout Cursor, _ depth: Double = 1, _ slow: Double = 1) -> Bool {
        if let (u, _) = c.during(0.44 * slow) {
            let b = pow(u.eased, 1.25) * depth
            stretch(-0.10 * b)
            wish.offset.y += 17 * b
            wish.depth -= 14 * b
            return false
        }
        if c.once() { push(0, -74 * depth); kick(2.2 * depth) }
        return !c.waits(0.36 * slow)
    }

    /// 한 번 두근.
    mutating func beat(_ c: inout Cursor, _ size: Double, _ length: Double) -> Bool {
        if c.once() { kickDeep(-0.7) }
        guard let (u, _) = c.during(length) else { return true }
        let b = pow(u, 0.75).hump
        wish.size += size * b
        wish.depth -= 18 * b
        return false
    }

    /// 부풀었다 가라앉는다.
    mutating func swell(_ c: inout Cursor, _ length: Double, _ size: Double, rise: Double, near: Double) -> Bool {
        guard let (u, _) = c.during(length) else { return true }
        let b = pow(u, 0.75).hump
        wish.size += size * b
        wish.offset.y -= rise * b
        wish.depth -= near * b
        return false
    }

    /// 방울 하나를 따른다: 가려는 쪽으로 늘어난 끝이 그대로 방울이 된다. 다 따르면 그 방울의 번호.
    mutating func pour(_ c: inout Cursor, _ amount: Double, over length: Double, reach: Double, to: Point,
                       pull: Double = 105, drag: Double = 15) -> Int? {
        let x = c.note(to.x), y = c.note(to.y), way = c.note((Point(x, y) - body.at).angle)
        if let (u, _) = c.during(length) { stretchOut(reach, way, u.strained); return nil }
        return c.note(spill(amount, reach, way, to: Point(x, y), pull: pull, drag: drag))
    }
    private mutating func stretchOut(_ reach: Double, _ way: Double, _ e: Double) {
        stretch(0.72 * reach * e, way)
        tip(0.026 * e, way)
        wish.offset -= Point(angle: way) * 6 * e
    }
    private mutating func spill(_ amount: Double, _ reach: Double, _ way: Double, to: Point, pull: Double, drag: Double) -> Int {
        let g = Point(angle: way), edge = body.reach(g.x, g.y) - stage.rest * (amount * 0.5).squareRoot() * 0.92
        also(.unpour(reach, way: way))
        return send(amount, from: body.at + g * edge, now: amount * 0.5, speed: g * 70, flow: 13) { $0.go(to, pull: pull, drag: drag) }
    }
    mutating func unpour(_ c: inout Cursor, _ reach: Double, _ way: Double) -> Bool {
        guard let (u, _) = c.during(0.34) else { return true }
        stretchOut(reach, way, 1 - u.eased)
        return false
    }

    // MARK: 나란히 도는 작은 움직임

    mutating func echo(_ c: inout Cursor, _ at: Point, _ depth: Double, _ width: Double) -> Bool {
        if c.waits(0.10) { return false }
        if c.once() { press(at.x, at.y, -0.42 * depth, width * 0.85) }
        if c.waits(0.11) { return false }
        press(at.x, at.y, 0.16 * depth, width)
        return true
    }

    mutating func hush(_ c: inout Cursor) -> Bool {
        guard c.waits(0.4) else { return true }
        ripples.calm(0.965)
        return false
    }

    mutating func cling(_ c: inout Cursor, _ force: Double, _ way: Double, _ reach: Double) -> Bool {
        guard let (u, _) = c.during(Tuning.Hand.cling) else { return true }
        let f = (u * 0.62 + 0.2).hump * force
        lure += Point(angle: way) * f * reach
        wish.depth -= Tuning.Hand.clingDepth * f
        return false
    }

    /// 돌아오는 길을 옆으로 부드럽게 휜다: 모두 더해 초당 push 만큼 민다.
    mutating func sway(_ c: inout Cursor, _ drop: Int, _ push: Double, _ length: Double) -> Bool {
        guard let (u, _) = c.during(length) else { return true }
        if self[drop].isReturning, self[drop].sip == nil { self[drop].speed.x += push * .pi / 2 / length * u.hump * Tuning.dt }
        return false
    }

    mutating func flatten(_ c: inout Cursor) -> Bool {
        guard let (u, _) = c.during(0.20) else { return true }
        stretch(-0.30 * (1 - u.eased))
        return false
    }

    // MARK: 자세

    mutating func hold(_ side: inout Side, _ pose: Pose) -> Bool {
        guard side.isHeld || abs(side.depth) > 0.004 || abs(side.going) > 0.02 else { return true }
        side.going += (70 * ((side.isHeld ? 1 : 0) - side.depth) - 11 * side.going) * Tuning.dt
        side.depth += side.going * Tuning.dt
        let b = side.depth
        switch pose {
        case .doze: wish.offset.y += 8 * b; wish.gloss.y += 0.12 * b
        case .lean: wish.offset.y += 14 * b; wish.size += 0.065 * b; wish.depth -= 18 * b; wish.gloss.y -= 0.18 * b
        case .near: comeNear(b)
        case .hushed: wish.thickness = 1 + 3 * b; wish.size += 0.055 * b; wish.offset.y += 6 * b; wish.gloss.y -= 0.14 * b
        case .perked:
            wish.offset.y -= 11 * b
            wish.size += 0.03 * b
            wish.gloss += Point(0.12 * b * sin((time - side.since) * 2.2), 0.08 * b)
        }
        return false
    }
}
