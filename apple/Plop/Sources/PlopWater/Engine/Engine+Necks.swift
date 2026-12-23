import Foundation

/// 목: 떨어질 때는 가늘어지다 툭 끊기고 끊긴 자리가 되튄다. 닿을 때는 좁게 붙었다가 넓어진다.
nonisolated extension Engine {
    /// 방울 하나에서 본 가장 가까운 물.
    private struct Neighbor {
        /// nil 이면 큰 물방울.
        var index: Int?
        var gap: Double, radius: Double, amount: Double, angle: Double
        var way: Point { Point(angle: angle) }
    }

    mutating func necks() {
        for i in drops.indices where drops[i].sip == nil {
            let base = (drops[i].radius * Tuning.Neck.size).held(Tuning.Neck.least, Tuning.Neck.most)
            let near = nearest(to: i)
            if drops[i].neck.width == nil { drops[i].neck = Drop.Neck(width: base, isJoined: (near?.gap ?? 0) < 0) }
            guard let near else { drops[i].neck.width = base; continue }
            if drops[i].isSkinOnly { graze(i, near.gap); continue }
            if drops[i].isOurs { pullTogether(i, near) }
            joinOrSnap(i, near)
            follow(i, near, base)
        }
    }

    private func nearest(to i: Int) -> Neighbor? {
        let drop = drops[i]
        var best: Int?, least = body.radius > 2 ? gap(from: drop, to: nil) : .infinity
        for j in drops.indices where j != i && drops[j].radius > 2 && (drop.kin == 0 || drop.kin != drops[j].kin) {
            let next = gap(from: drop, to: j)
            if next < least { (best, least) = (j, next) }
        }
        guard least < .infinity else { return nil }
        guard let best else { return Neighbor(gap: least, radius: body.radius, amount: 1, angle: (body.at - drop.at).angle) }
        let other = drops[best]
        return Neighbor(index: best, gap: least, radius: other.radius, amount: other.amount == 0 ? 1 : other.amount, angle: (other.at - drop.at).angle)
    }

    /// 두 겉면 사이의 틈. other 가 nil 이면 큰 물방울까지.
    private func gap(from drop: Drop, to other: Int?) -> Double {
        let off = other.map { drops[$0].at - drop.at } ?? body.at - drop.at
        let deep = other.map { drops[$0].depth - drop.depth } ?? body.depth - drop.depth
        let size = ((off * off).sum() + deep * deep).squareRoot(), far = size > 0 ? size : 1
        let x = off.x / far, y = off.y / far, z = deep / far
        return far - (other.map { drops[$0].reach(-x, -y, -z) } ?? body.reach(-x, -y, -z)) - drop.reach(x, y, z)
    }

    /// 살갗만 닿은 채 머문다.
    private mutating func graze(_ i: Int, _ gap: Double) {
        typealias N = Tuning.Neck
        if gap < N.skinTouch, !drops[i].neck.hasTouched {
            drops[i].neck.hasTouched = true
            feel(.touch, 0.4, drops[i].at, drops[i].radius)
        } else if gap > N.skinLeave {
            drops[i].neck.hasTouched = false
        }
        drops[i].neck.isJoined = false
        settle(i, to: N.skin, by: N.skinFollow)
    }

    /// 목이 이어진 동안, 그리고 닿기 직전에 서로 당긴다. 가늘어질수록 힘이 풀린다.
    private mutating func pullTogether(_ i: Int, _ near: Neighbor) {
        typealias N = Tuning.Neck
        let drop = drops[i], gap = near.gap, call = stage.rest * N.callAt
        guard gap > 0 else { return }
        var pull = 0.0
        if drop.neck.isJoined { pull = 1 - (gap / longest(drop, near)).capped } else if drop.isReturning, gap < call {
            pull = N.call * (1 - gap / call) * (1 - gap / call)
        }
        guard pull > 0 else { return }
        let way = near.way, most = drop.isReturning ? N.comingPull : drop.isPinned ? N.pinnedPull : N.leavingPull
        let force = most * pull * drop.calm, ratio = weight(drop, near)
        drops[i].speed += way * force * Tuning.dt
        drops[i].neck.tug = pull
        drops[i].neck.way = way
        if let j = near.index { drops[j].speed -= way * force * ratio * 0.5 * Tuning.dt } else {
            lure -= way * pull * (ratio * N.bodyShare).capped
            body.speed -= way * force * drop.amount * Tuning.dt
        }
    }

    private mutating func joinOrSnap(_ i: Int, _ near: Neighbor) {
        typealias N = Tuning.Neck
        let drop = drops[i], most = longest(drop, near)
        if near.gap < 0 {
            if !drop.neck.isJoined, drop.isOurs, !drop.isSeated, !drop.isReturning { drops[i].kick(N.greet * drop.calm, near.angle) }
            drops[i].neck.isJoined = true
            drops[i].neck.thinning = 0
        } else if drop.neck.isJoined {
            drops[i].neck.thinning += Tuning.dt * (near.gap / (0.35 * most)).eased
            guard near.gap > most || drops[i].neck.thinning > patience(drop, near) else { return }
            drops[i].neck.isJoined = false
            if drop.isOurs { snap(i, near, (near.gap / most).capped) }
        }
    }

    /// 툭 끊긴다. 끊긴 두 자리가 되튄다.
    private mutating func snap(_ i: Int, _ near: Neighbor, _ force: Double) {
        typealias N = Tuning.Neck
        let drop = drops[i], ratio = weight(drop, near), g = near.angle, way = near.way
        feel(.snap, (0.4 + 0.6 * force) * (drop.radius / 22).squareRoot(), drop.at, drop.radius)
        drops[i].kick(-N.snap * force * drop.calm, g)
        if let j = near.index { drops[j].kick(-N.snapOther * force * ratio * drop.calm, g); return }
        kick(-N.snapBody * force * ratio, g)
        kickTip(N.snapTip * force * ratio, g)
        push(way.x * N.snapPush * force * ratio, way.y * N.snapPush * force * ratio)
        press(-way.x * N.snapRipple.at, -way.y * N.snapRipple.at, N.snapRipple.depth * force, N.snapRipple.width)
        guard drop.isPinned else { return }
        body.shape.tip(N.tailTip, g + .pi)   // 끌리던 뒤끝은 한 번에 사라지지 않고 오므라든다
        body.shape.stretch(N.tailStretch, way)
    }

    /// 잇는 폭이 지금 틈에 맞는 폭을 따라간다.
    private mutating func follow(_ i: Int, _ near: Neighbor, _ base: Double) {
        typealias N = Tuning.Neck
        let drop = drops[i], gap = near.gap
        guard drop.neck.isJoined else { settle(i, to: base * 0.5, by: N.apart); return }
        guard gap >= 0 else { settle(i, to: base * (drop.isPinned ? N.pinnedSize : 1), by: drop.isPinned ? N.pinnedFollow : N.settle); return }
        let left = 1 - (gap / longest(drop, near)).capped, worn = (drop.neck.thinning / patience(drop, near)).eased
        settle(i, to: 2 * gap + N.longest * min(drop.radius, near.radius) * left * (1 - N.thin * worn) + N.thread,
               by: drop.isPinned ? N.pinnedFollow : N.thinning)
    }
    private mutating func settle(_ i: Int, to width: Double, by rate: Double) {
        let now = drops[i].neck.width ?? width
        drops[i].neck.width = now + (min(Tuning.Neck.widest, width) - now) * min(1, Tuning.dt * rate)
    }

    private func longest(_ drop: Drop, _ near: Neighbor) -> Double {
        typealias N = Tuning.Neck
        let most = N.longest * min(drop.radius, near.radius) + N.longestPlus
        return drop.isPinned ? most * (N.pinned + N.pinnedRun * min(N.pinnedRunMost, body.speed.length / stage.rest)) : most
    }
    private func patience(_ drop: Drop, _ near: Neighbor) -> Double { Tuning.Neck.last + Tuning.Neck.lastSize * min(drop.radius, near.radius) }
    /// 큰 것에 견준 방울의 무게.
    private func weight(_ drop: Drop, _ near: Neighbor) -> Double { (drop.amount / near.amount).capped.squareRoot() }
}
