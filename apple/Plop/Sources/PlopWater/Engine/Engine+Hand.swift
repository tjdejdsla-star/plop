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
    var isOn = false, isBig = false
    /// 끌고 온 길과, 다음 방울이 떨어질 길.
    var gone = 0.0, next = 0.0
    var lastHome = -9.0
    var left: [Left] = []
    /// 남아 있는 방울. free 는 몸에서 떨어진 뒤, age 는 생긴 뒤 지난 시간.
    struct Left: Sendable { let drop: Int, stay: Double; var free = 0.0, age = 0.0 }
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

    /// 빠르게 끌면 몸 뒤로 물이 조금 떨어져 남았다가, 잠시 뒤 뒤따라와 당겨 붙는다.
    private mutating func leaveTrail() {
        typealias T = Tuning.Trail
        for i in trail.left.indices.reversed() where !isOut(trail.left[i].drop) { trail.left.remove(at: i) }
        let speed = body.speed.length, rest = stage.rest
        if hand.isDragging, !trail.isOn { trail.gone = 0; trail.next = rest * dice.between(T.first.0, T.first.1) }
        trail.isOn = hand.isDragging
        if hand.isDragging, !body.isHidden {
            trail.gone += speed * Tuning.dt
            let ours = drops.reduce(0) { $0 + ($1.isOurs ? 1 : 0) }
            if trail.gone > trail.next, speed > rest * T.speed, trail.left.count < T.most, ours == trail.left.count { shed(speed) }
        }
        for i in trail.left.indices { follow(i) }
    }

    private mutating func shed(_ speed: Double) {
        typealias T = Tuning.Trail
        trail.isBig.toggle()
        let range = trail.isBig ? T.big : T.small, amount = dice.between(range.0, range.1)
        let id = send(amount, from: body.at - body.speed * (body.radius * T.behind / speed), now: amount * 0.5,
                      speed: body.speed * T.keep, flow: T.flow, jolt: T.jolt) {
            $0.go($0.at + $0.speed * T.ahead, pull: T.pull, drag: T.drag)
        }
        trail.left.append(Trail.Left(drop: id, stay: dice.between(T.stay.0, T.stay.1)))
        trail.gone = 0
        trail.next = stage.rest * dice.between(T.next.0, T.next.1)
        kick(-T.recoil)
    }

    /// 남은 방울 하나: 머물다가, 때가 되거나 몸이 다시 다가오면 돌아온다.
    private mutating func follow(_ i: Int) {
        typealias T = Tuning.Trail
        var left = trail.left[i], drop = self[left.drop]
        guard !drop.isReturning else { return }
        left.age += Tuning.dt
        if !drop.neck.isJoined { left.free += Tuning.dt }
        let (gap, way) = approach(of: drop)
        drop.go(drop.target - way * (T.creep * (left.free / left.stay).eased * Tuning.dt))
        let isMet = left.free > T.meetAfter && gap < stage.rest * T.meetGap && ((body.speed - drop.speed) * way).sum() > T.meetSpeed
        if left.free > left.stay || left.age > left.stay + T.longer || isMet, time > trail.lastHome + T.apart {
            trail.lastHome = time
            drop.comeHome(T.brisk)
        }
        trail.left[i] = left
        self[left.drop] = drop
    }
}
