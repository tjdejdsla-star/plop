import Foundation

/// 손: 누르기, 끌기, 지나간 자리에 남는 물.
nonisolated struct Hand: Sendable {
    /// 손이 데려간 만큼(쉬는 자리에서 잰 거리)과 데려갈 자리.
    var at = Point.zero, speed = Point.zero, target = Point.zero
    var isDragging = false, isPressing = false
    /// 눌린 깊이(0~1)와 눌린 자리(반지름 기준), 누르고 있은 시간.
    var dent = 0.0, denting = 0.0, touch = Point.zero, pressed = 0.0
}

/// 지나간 자리.
nonisolated struct Trail: Sendable {
    var isOn = false
    /// 미끄러진 길, 물이 걸릴 다음 자리까지의 길, 거기 남을 방울의 반지름, 가운데에서 비켜난 만큼(반지름 기준).
    var gone = 0.0, need = 0.0, radius = 0.0, aside = 0.0
    /// 몸이 느려진 뒤 지난 시간과, 앞엣것이 떠난 때.
    var slowed = 0.0, called = 0.0
    var left: [Left] = []
    /// 남아 있는 방울. stay 는 계속 끌고 다닐 때 머물 시간, free 는 떨어진 뒤, age 는 생긴 뒤 지난 시간, leave 는 떠날 때.
    struct Left: Sendable { let drop: Int, stay: Double; var free = 0.0, age = 0.0, leave: Double? }
}

nonisolated extension Engine {
    /// 손가락이 큰 물방울에 닿았다. 자리는 반지름 기준.
    mutating func touch(_ at: Point, isSilent: Bool = false) {
        hand.touch = at
        hand.isPressing = true
        if !isSilent { press(at.x * 0.85, at.y * 0.85, 5, 0.13) }
    }

    /// 끄는 동안. 자리는 쉬는 자리에서 잰 거리.
    mutating func drag(to target: Point) {
        hand.isPressing = false
        hand.target = target
        guard !hand.isDragging else { return }
        hand.isDragging = true
        act = nil; reaction = nil
        sides.removeAll(keepingCapacity: true); nextSides.removeAll(keepingCapacity: true)
        body.isHidden = false
        situation = .trail
        for i in drops.indices where drops[i].isOurs { drops[i].comeHome(1.15) }
    }

    /// 손을 뗐다. 끌던 중이면 제자리로 출렁이며 돌아간다.
    mutating func letGo() {
        hand.isPressing = false
        guard hand.isDragging else { return }
        hand.isDragging = false
        hand.target = .zero
        kick(Tuning.Hand.letGo, hand.at.angle)
    }

    mutating func moveHand() {
        typealias H = Tuning.Hand
        let dt = Tuning.dt, pull = hand.isDragging ? H.pull : H.freePull, drag = hand.isDragging ? H.drag : H.freeDrag
        hand.speed += (pull * (hand.target - hand.at) - drag * hand.speed) * dt
        hand.at += hand.speed * dt
        center = stage.home + hand.at
        if hand.isDragging {   // 손끝에 붙어 끌려가고 뒤가 무겁게 남는다.
            wish.pull = Tuning.Body.heldPull
            wish.drag = Tuning.Body.heldDrag
            let off = center - body.at, far = off.length
            if far > 1 { lure += off / far * min(1, far / (body.radius * H.lure + 1)) }
        }
        let drag2 = hand.isPressing ? H.dentDrag : H.undentDrag
        hand.denting += (H.dentPull * ((hand.isPressing ? 1 : 0) - hand.dent) - drag2 * hand.denting) * dt
        hand.dent = max(0, hand.dent + hand.denting * dt)
        if hand.isPressing {
            hand.pressed += dt
            let flat = 1 - exp(-hand.pressed * H.spread)
            wish.size += H.spreadSize * flat - H.spreadSink
            wish.shape.stretchDeep(-H.spreadFlat * flat)
        } else if hand.pressed > 0 {
            also(.cling(0.55 + 0.45 * min(1, hand.pressed * 2.5), way: hand.touch.angle, reach: min(1, hand.touch.length * 1.6)))
            hand.pressed = 0
        }
        leaveTrail()
    }

    // MARK: 지나간 자리

    /// 바닥에는 물이 걸리는 데가 드문드문 있어서, 몸이 지나가면 거기 걸린 물만 몇 방울 남는다. 그래서 줄지어 서지 않고 지나간 너비 안에 흩어진다.
    /// 남은 것은 가만히 붙어 있다가 몸이 멈추면 가까운 것부터 당겨져, 저마다 몸이 있는 쪽으로 곧장 미끄러져 온다. 제자리에서 사라지는 것은 없다.
    private mutating func leaveTrail() {
        typealias T = Tuning.Trail
        let speed = body.speed.length
        if !trail.left.isEmpty { trail.left = trail.left.filter { isOut($0.drop) } }
        if hand.isDragging, !trail.isOn { findSpot(T.first) }
        trail.isOn = hand.isDragging
        if trail.isOn, !body.isHidden { pass(speed) }
        trail.slowed = !trail.isOn || speed < stage.rest * T.slow ? trail.slowed + Tuning.dt : 0
        for i in trail.left.indices { wait(i) }
    }

    /// 물이 걸릴 다음 자리와 거기 남을 크기를 정한다.
    private mutating func findSpot(_ share: Double = 1) {
        typealias T = Tuning.Trail
        let u = dice.roll(), isBig = dice.roll() < T.bigOdds
        trail.gone = 0
        trail.radius = isBig ? dice.between(T.big.0, T.big.1) : T.small.0 + T.small.1 * u * u
        trail.aside = dice.between(-1, 1)
        trail.aside = T.aside * (trail.aside + dice.between(-1, 1))
        trail.need = stage.rest * min(T.needMost, T.need - T.needMore * log(1 - T.needOdds * dice.roll())) * share
    }

    /// 미끄러져 가다가 물이 걸리는 자리를 지나면 몸 밑에서 한 방울이 드러난다.
    private mutating func pass(_ speed: Double) {
        typealias T = Tuning.Trail
        let rest = stage.rest
        trail.gone += speed * ((speed / rest - T.from) / T.over).eased * Tuning.dt / (1 + speed / (rest * T.skim))
        guard trail.gone > trail.need, speed > rest * T.least, trail.left.count < T.most,
              drops.reduce(0, { $0 + ($1.isOurs ? 1 : 0) }) == trail.left.count else { return }
        let way = Point(angle: (-body.speed).angle + asin(trail.aside))
        if shed(trail.radius, at: body.at + way * (body.radius - trail.radius * T.inset)) { findSpot() } else { trail.gone -= rest * T.taken }
    }

    private mutating func shed(_ radius: Double, at place: Point) -> Bool {
        typealias T = Tuning.Trail
        let isTaken = trail.left.contains { let drop = self[$0.drop]; return (drop.at - place).length < stage.rest * drop.goal.squareRoot() + radius + T.room }
        guard !isTaken else { return false }
        let amount = radius * radius / (stage.rest * stage.rest)
        let id = send(amount, from: place, now: amount * T.filled, speed: body.speed * T.keep, flow: T.flow, jolt: T.jolt) {
            $0.pull = 0
            $0.drag = T.drag
            $0.isPinned = true
            $0.kin = -1
        }
        trail.left.append(Trail.Left(drop: id, stay: dice.between(T.stay.0, T.stay.1)))
        return true
    }

    /// 남은 방울 하나: 그 자리에 붙어 있다가 당기는 힘이 닿으면 떠난다.
    private mutating func wait(_ i: Int) {
        typealias T = Tuning.Trail
        var left = trail.left[i], drop = self[left.drop]
        guard !drop.isReturning else { return }
        let (gap, way) = approach(of: drop)
        left.age += Tuning.dt
        if !drop.neck.isJoined { left.free += Tuning.dt }
        let isMet = left.free > T.settled && gap < drop.radius * T.metGap.0 + T.metGap.1 && ((body.speed - drop.speed) * way).sum() > T.metSpeed
        if isMet || drop.neck.isJoined && left.age > T.stuck {
            drop.comeHome(T.metBrisk)
            drop.reel = 1
        } else {
            if trail.slowed == 0, left.free < left.stay { left.leave = nil } else if left.leave == nil, left.free > T.rest, trail.slowed > T.slowFor || time - trail.called > T.apart {
                left.leave = time + (trail.slowed > 0 ? T.call + max(0, gap) / (stage.rest * T.reach) * dice.between(T.uneven.0, T.uneven.1) : 0)
            }
            if let leave = left.leave, time >= leave {
                drop.comeHome(T.brisk)
                drop.reel = dice.between(T.pace.0, T.pace.1)
                trail.called = time
            }
        }
        trail.left[i] = left
        self[left.drop] = drop
    }
}
