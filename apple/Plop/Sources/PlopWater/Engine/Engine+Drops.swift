import Foundation

/// 떨어져 나온 방울: 내보내기, 날아가기, 돌아와 한 덩어리로 들어오기.
nonisolated extension Engine {
    /// 번호로 부르는 방울. 이미 없어진 번호는 읽으면 빈 방울이고, 고쳐도 아무 일도 없다.
    subscript(id: Int) -> Drop {
        get { drops.first { $0.id == id } ?? Drop(id: id, at: body.at, goal: 0) }
        set { if let i = drops.firstIndex(where: { $0.id == id }) { drops[i] = newValue } }
    }
    func isOut(_ id: Int) -> Bool { drops.contains { $0.id == id } }
    /// 큰 물방울에서 덜어 낸 방울이 아직 나와 있다.
    var hasDropsOut: Bool { drops.contains(where: \.isOurs) }

    /// 방울 하나를 내보내고 번호를 준다. 이미 너무 많이 나와 있으면 내보내지 않는다.
    @discardableResult
    mutating func send(_ amount: Double, from place: Point, now: Double = 0, speed: Point? = nil, flow: Double = 9,
                       jolt: Double = 1, with change: (inout Drop) -> Void = { _ in }) -> Int {
        var drop = Drop(id: nextID, at: place, goal: amount)
        nextID += 1
        drop.speed = speed ?? body.speed * 0.5
        drop.amount = now
        drop.flow = flow
        drop.jolt = jolt
        drop.radius = stage.rest * now.squareRoot()
        change(&drop)
        if drops.count < Tuning.Drop.most { drops.append(drop) }
        return drop.id
    }
    mutating func remove(_ id: Int) { drops.removeAll { $0.id == id } }

    /// 밖에서 온 방울을 그 자리, 그 크기, 그 빠르기 그대로 이어받아 들인다.
    @discardableResult
    mutating func receive(_ place: Point, radius: Double, speed: Point = .zero, brisk: Double = 0.9, jolt: Double = 1) -> Int {
        let amount = radius * radius / (stage.rest * stage.rest)
        return send(amount, from: place, now: amount, speed: speed, jolt: jolt) { $0.isGuest = true; $0.comeHome(brisk) }
    }

    mutating func moveDrops() {
        var i = 0
        while i < drops.count {
            if moveDrop(i) { i += 1 } else { drops.remove(at: i) }
        }
    }

    /// 한 걸음 움직인다. 큰 물방울에 다 들어왔으면 거짓.
    private mutating func moveDrop(_ i: Int) -> Bool {
        typealias D = Tuning.Drop
        if drops[i].sip != nil { return sip(i) }
        var drop = drops[i]
        drop.amount += (drop.goal - drop.amount) * min(1, Tuning.dt * drop.flow)
        if drop.isReturning {
            let (gap, way) = approach(of: drop)
            if canSip(drop, gap) {
                drop.sip = meeting(of: drop, gap, way)
                drops[i] = drop
                return sip(i)
            }
            if let pace = drop.reel { reel(&drop, pace, gap, way) } else { fly(&drop, i, gap, way) }
        } else {
            drop.speed += (drop.pull * (drop.target - drop.at) - drop.drag * drop.speed) * Tuning.dt
            drop.sinking += (drop.pull * (drop.targetDepth - drop.depth) - drop.drag * drop.sinking) * Tuning.dt
            drop.at += drop.speed * Tuning.dt
            drop.depth += drop.sinking * Tuning.dt
        }
        drop.radius = stage.rest * max(0, drop.amount).squareRoot() * (drop.isOrbiting ? 1 - drop.depth / D.depth : 1)
        let speed = drop.speed.length
        var wish = SIMD4<Double>.zero
        if speed > Tuning.Body.still { wish += Drop.stretched(min(D.runMost, speed * D.runStretch), drop.speed / speed) }
        if drop.strain != 0 { wish += Drop.stretched(drop.strain, Point(0, 1)) }
        if drop.neck.tug > 0.01 { wish += Drop.stretched(D.tugStretch * drop.neck.tug, drop.neck.way) }
        drop.neck.tug = 0
        drop.quiver(to: wish.resisted(from: D.wish.0, to: D.wish.1), rate: min(D.rateMost, Self.rate(drop.radius)), ring: D.ring)
        let isIn = drop.isReturning && arrives(&drop)
        drops[i] = drop
        return !isIn
    }

    /// 작은 방울일수록 빨리 떤다.
    private static func rate(_ radius: Double) -> Double {
        Tuning.Drop.rate * pow(Tuning.size / max(radius, Tuning.Drop.rateFrom), Tuning.Drop.ratePower)
    }

    /// 이어지지 않은 채 겹쳐 들어온 방울. 다 들어왔으면 참.
    private mutating func arrives(_ drop: inout Drop) -> Bool {
        let way = body.at - drop.at, deep = body.depth - drop.depth, far = ((way * way).sum() + deep * deep).squareRoot()
        if !drop.hasBumped, body.radius > 10, far < body.radius * 0.98 {
            drop.hasBumped = true
            let from = Point(drop.speed.x == 0 ? way.x : drop.speed.x, drop.speed.y == 0 ? way.y : drop.speed.y)
            jolt(from, by: drop, drop.amount, 1)
        }
        guard far + drop.radius * 0.9 < body.radius * 0.9 || far < 3, drop.reel == nil || drop.amount <= Tuning.Reel.melted else { return false }
        absorb(drop)
        return true
    }
    private mutating func jolt(_ way: Point, by drop: Drop, _ amount: Double, _ share: Double) {
        let strength = (amount.squareRoot() * Tuning.Drop.bump).held(Tuning.Drop.bumpLeast, 1) * drop.jolt * share
        feel(.join, strength * 0.6, drop.at, drop.radius)
        bump(toward: way, strength)
        news.append(.joined(drop: drop.id))
    }
    /// 물을 큰 물방울에 보탠다.
    private mutating func absorb(_ drop: Drop) {
        guard drop.isOurs else { body.growth += Tuning.Drop.guestSwell * drop.amount; return }
        let both = (body.radius * body.radius + drop.radius * drop.radius).squareRoot()
        body.radius = max(body.radius, min(stage.rest * wish.size, both))
        body.growth = max(body.growth, 0)
        share = max(share, min(1, body.radius / stage.rest))
    }

    // MARK: 돌아오는 길

    /// 큰 물방울과의 틈과, 큰 물방울에서 본 방향.
    func approach(of drop: Drop) -> (gap: Double, way: Point) {
        let off = drop.at - body.at, far = off.length, way = far > 0 ? off / far : off
        return ((far > 0 ? far : 1) - surfaces(drop, way), way)
    }
    /// 그 방향으로 잰 두 겉면까지의 거리의 합.
    private func surfaces(_ drop: Drop, _ way: Point) -> Double { body.reach(way.x, way.y) + drop.reach(-way.x, -way.y) }
    /// 서로 당기기 시작하는 틈.
    private func zone(_ drop: Drop) -> Double {
        typealias R = Tuning.Return
        return stage.rest * R.zone * (drop.radius / R.zoneSize).held(R.zoneLeast, 1)
    }

    /// 틈이 gap 일 때 다가오는 빠르기. 여럿이면 가까운 것부터 하나씩 닿는다.
    private func pacing(_ drop: Drop, _ gap: Double) -> Double {
        typealias R = Tuning.Return
        let mine = (drop.at - body.at).length - drop.radius
        var ahead = 0
        for other in drops where other.id != drop.id && other.isReturning {
            if other.sip != nil || (other.at - body.at).length - other.radius < mine { ahead += 1 }
        }
        let speed = min(R.most, stage.rest * (R.near + R.far * max(0, gap - zone(drop)) / stage.rest))
        return speed * drop.brisk * (drop.isHurried ? R.hurried : 1) / (1 + R.queue * Double(min(ahead, 3)))
    }

    private mutating func fly(_ drop: inout Drop, _ i: Int, _ gap: Double, _ way: Point) {
        typealias R = Tuning.Return
        let dt = Tuning.dt
        drop.returned += dt
        let speed = drop.speed - body.speed, closing = -(speed * way).sum(), want = pacing(drop, gap)
        let gain = (want - closing) * (closing < want ? R.gain * (drop.returned / R.start).eased : R.brake) * dt
        let keep = 1 - min(1, (R.straighten + R.straightenNear * (1 - gap / (stage.rest * R.straightenAt)).eased) * dt)
        drop.speed = body.speed - way * (closing + gain) + (speed + closing * way) * keep
        drop.at += drop.speed * dt
        drop.sinking += (R.depthPull * (body.depth - drop.depth) - R.depthDrag * drop.sinking) * dt
        drop.depth += drop.sinking * dt
    }

    /// 바닥에 남았던 방울이 당겨져 온다. 붙어 있던 자리에서 먼저 몸 쪽으로 기울고, 떨어지면 미끄러지며 빨라져 몸이 지금 있는 쪽으로 곧장 온다.
    /// 바닥에 있던 물이라 몸이 달린다고 함께 달리지 않는다. 거의 다 와서야 몸의 빠르기에 맞춘다.
    private mutating func reel(_ drop: inout Drop, _ pace: Double, _ gap: Double, _ way: Point) {
        typealias R = Tuning.Reel
        let rest = stage.rest, near = 1 - (gap / (rest * R.join)).eased
        drop.returned += Tuning.dt
        if gap < -drop.radius * R.deep { drop.goal = 0; drop.flow = R.melt }
        drop.neck.tug = R.lean * (drop.returned / R.leanIn).eased * (1 - ((drop.returned - R.leanAt) / R.leanOut).eased)
        drop.neck.way = way
        let speed = min(rest * R.most, rest * R.near + R.far * max(0, gap - zone(drop))) * pace
        let follow = min(1, R.gain * ((drop.returned - R.wait) / R.start).eased * Tuning.dt)
        drop.speed += (body.speed * near - way * speed - drop.speed) * follow
        drop.at += drop.speed * Tuning.dt
        drop.depth += (body.depth - drop.depth) * Tuning.dt * R.depthFollow
        drop.sinking = 0
    }

    // MARK: 빨려 들기

    private func canSip(_ drop: Drop, _ gap: Double) -> Bool {
        typealias S = Tuning.Sip
        return !drop.neck.isJoined && drop.neck.width != nil && !drop.isSkinOnly && drop.radius >= S.least && !body.isHidden
            && body.radius >= drop.radius * S.roomy && gap <= zone(drop) && gap >= -drop.radius * S.deep
    }

    private func meeting(of drop: Drop, _ gap: Double, _ way: Point) -> Drop.Sip {
        typealias S = Tuning.Sip
        // 이 걸음에 큰 물방울이 간 만큼은 방울도 함께 간다. 그래야 이어지는 순간 걸음이 끊기지 않는다.
        let speed = drop.speed - body.speed, far = (drop.at + body.speed * Tuning.dt - body.at).length, closing = max(0, -(speed * way).sum())
        let base = stage.rest * drop.brisk * (drop.isHurried ? Tuning.Return.hurried : 1)
        let link = min(gap * S.linkShare, S.linkSize * drop.radius + S.link)
        return Drop.Sip(
            far: far, speed: closing, base: closing.held(base * S.slow, base * S.quick),
            start: gap, link: link, greet: min(gap, link + S.greetSize * drop.radius + S.greet),
            angle: way.angle, spin: ((speed.y * way.x - speed.x * way.y) / far).held(-S.spin, S.spin),
            radius: drop.radius, amount: drop.amount, width: drop.neck.width ?? 0
        )
    }

    /// 빨려 드는 한 걸음. 다 들어왔으면 거짓.
    private mutating func sip(_ i: Int) -> Bool {
        typealias S = Tuning.Sip
        var drop = drops[i]
        guard var p = drop.sip else { return true }
        let dt = Tuning.dt * pace, size = (p.amount.squareRoot() * 2.4).capped
        p.time += dt
        p.angle += p.spin * dt
        p.spin *= 1 - S.spinFade * dt
        let way = Point(angle: p.angle), touch = surfaces(drop, way)
        let near = ((p.start - (p.far - touch)) / max(1, p.start - p.link)).eased
        let want = p.base * ((p.inside - S.restFrom) / S.restOver).eased.between(1 + S.draw * near + S.gulp * (p.inside * 4).eased, S.rest)
        p.speed += (want - p.speed) * (want > p.speed ? S.gain : S.brake * (p.speed / want).held(1, S.brakeMost)) * dt
        p.far -= p.speed * dt
        let gap = p.far - touch
        p.inside = max(p.inside, ((p.link - gap) / (p.link + S.depth * p.radius)).capped)
        drop.amount = p.amount * (1 - S.melt * ((p.inside - S.meltFrom) / (1 - S.meltFrom)).eased)
        drop.goal = drop.amount
        drop.radius = stage.rest * drop.amount.squareRoot()
        drop.neck.width = width(p, gap)
        wish.size += S.swell * size * (p.inside * S.swellUntil).hump
        if !drop.hasBumped, p.inside > S.bumpAt {
            drop.hasBumped = true
            jolt(-way, by: drop, p.amount, S.bump)
        }
        if p.inside >= 1 || p.far < body.radius * 0.5 || p.time > S.longest { absorb(drop); return false }

        let tug = near * (1 - ((p.inside - 0.05) / 0.80).eased)
        lure += way * tug * size
        let flat = S.flatten * ((p.inside - S.flattenFrom) / S.flattenOver).eased
        drop.quiver(to: Drop.stretched(S.stretch * tug - flat, way), rate: Self.rate(p.radius) * S.rate, ring: S.ring)
        let place = body.at + way * p.far
        drop.speed = (place - drop.at) / Tuning.dt
        drop.at = place
        drop.target = place
        drop.depth += (body.depth - drop.depth) * Tuning.dt * S.depthFollow
        drop.sinking = 0
        drop.sip = p
        drops[i] = drop
        return true
    }

    /// 두 겉면을 잇는 폭. 틈보다 넓으면 겉면이 마중 나가고, 틈의 두 배를 넘으면 이어진다.
    private func width(_ p: Drop.Sip, _ gap: Double) -> Double {
        if gap > p.link, p.inside == 0 {
            return ((p.greet - gap) / max(0.5, p.greet - p.link)).eased.between(max(0.7, min(p.width, gap)), 2 * gap + p.radius * 0.06)
        }
        let open = p.radius * (0.06 + 0.40 * (1 - exp(-p.inside * 14)) + 0.35 * (p.inside * 1.3).eased)
        return ((p.inside - 0.45) / 0.55).eased.between(2 * max(gap, 0) + open, 1.5)
    }
}
