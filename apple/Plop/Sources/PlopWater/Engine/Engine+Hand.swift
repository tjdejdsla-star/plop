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
    /// 뒤끝이 끌려온 길, 다음 방울만큼 물이 모이는 길, 그 방울의 반지름.
    var gone = 0.0, need = 0.0, radius = 0.0
    /// 몸이 느려진 뒤 지난 시간과, 남은 것이 가장 오래 머물 시간.
    var slowed = 0.0, stay = 0.0
    /// 남은 것들이 돌아오는 중. 그동안에는 새로 남기지 않는다.
    var isCalled = false
    /// 몸이 지나온 길.
    var path: [Point] = []
    var left: [Left] = []
    /// 남아 있는 방울. at 은 길의 몇 번째에서 떨어졌나, free 는 끊긴 뒤, age 는 생긴 뒤 지난 시간, leave 는 떠날 때.
    struct Left: Sendable { let drop: Int, at: Int; var free = 0.0, age = 0.0, leave: Double? }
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

    /// 빗물이 유리를 지나간 자리처럼: 뒤끝이 끌리다 끊겨 몇 방울 남고, 잠시 뒤 가까운 것부터 지나온 길을 밟아 쪼로로 들어온다.
    /// 제자리에서 사라지는 것은 없다.
    private mutating func leaveTrail() {
        typealias T = Tuning.Trail
        let speed = body.speed.length
        if !trail.left.isEmpty {
            trail.left = trail.left.filter { isOut($0.drop) }
            if trail.left.isEmpty { trail.isCalled = false; trail.path.removeAll(keepingCapacity: true) }
        }
        if hand.isDragging, !trail.isOn {
            if trail.left.isEmpty { trail.path.removeAll(keepingCapacity: true) }
            gatherTail(T.first)
            trail.stay = dice.between(T.stay.0, T.stay.1)
        }
        trail.isOn = hand.isDragging
        if trail.isOn || !trail.left.isEmpty, trail.path.last.map({ (body.at - $0).length > 5 }) ?? true { trail.path.append(body.at) }
        if trail.isOn, !body.isHidden, !trail.isCalled { dragTail(speed) }
        trail.slowed = speed < stage.rest * T.slow ? trail.slowed + Tuning.dt : 0
        for i in trail.left.indices { wait(i) }
        callTrail()
    }

    /// 다음에 남을 방울의 크기와, 그만큼 물이 모이는 길을 정한다.
    private mutating func gatherTail(_ share: Double = 1) {
        typealias T = Tuning.Trail
        let u = dice.roll(), more = T.sizeMore * u * u.between(T.sizeEven, 1)
        trail.gone = 0
        trail.radius = T.size + more
        trail.need = stage.rest * (T.need + T.needSize * more + dice.between(T.uneven.0, T.uneven.1)) * share
    }

    /// 뒤끝이 끌리다가, 물이 모이면 끊긴다.
    private mutating func dragTail(_ speed: Double) {
        typealias T = Tuning.Trail
        let flow = ((speed / stage.rest - T.from) / T.over).eased, ours = drops.reduce(0) { $0 + ($1.isOurs ? 1 : 0) }
        trail.gone += speed * flow * Tuning.dt
        guard flow > 0, trail.left.count < T.most, ours == trail.left.count else { return }
        let back = (-body.speed).angle, grown = ((trail.gone / trail.need - T.tailFrom) / T.tailOver).eased * flow
        tip(T.tailTip * grown * trail.radius / T.tailSize, back)
        stretch(T.tailStretch * grown, back)
        guard trail.gone > trail.need, speed > stage.rest else { return }
        let way = Point(angle: back + dice.between(-T.aside, T.aside))
        shed(trail.radius, at: body.at + way * (body.radius - trail.radius * T.inset), filled: T.filled)
        kick(-T.recoil, back)
        gatherTail()
    }

    private mutating func shed(_ radius: Double, at place: Point, filled: Double) {
        typealias T = Tuning.Trail
        let isTaken = trail.left.contains { let drop = self[$0.drop]; return (drop.at - place).length < stage.rest * drop.goal.squareRoot() + radius + T.room }
        guard !isTaken else { return }
        let amount = radius * radius / (stage.rest * stage.rest)
        let id = send(amount, from: place, now: amount * filled, speed: body.speed * T.keep, flow: T.flow, jolt: T.jolt) {
            $0.pull = 0
            $0.drag = T.drag
            $0.isPinned = true
            $0.kin = -1
        }
        trail.left.append(Trail.Left(drop: id, at: trail.path.count - 1))
    }

    /// 남은 방울 하나: 그 자리에 붙어 있다가 부르면 떠난다.
    private mutating func wait(_ i: Int) {
        typealias T = Tuning.Trail
        var left = trail.left[i], drop = self[left.drop]
        guard !drop.isReturning else { return }
        let (gap, way) = approach(of: drop)
        left.age += Tuning.dt
        if !drop.neck.isJoined {
            if left.free == 0, !trail.isCalled, drop.radius > T.beadFrom, trail.left.count < T.most, dice.roll() < T.beadOdds {
                let place = drop.at - way * (drop.radius + dice.between(T.beadGap.0, T.beadGap.1))
                shed(dice.between(T.bead.0, T.bead.1), at: place, filled: T.beadFilled)
            }
            left.free += Tuning.dt
        }
        let isMet = left.free > T.settled && gap < drop.radius * T.metGap.0 + T.metGap.1 && ((body.speed - drop.speed) * way).sum() > T.metSpeed
        if isMet || drop.neck.isJoined && left.age > T.stuck { drop.comeHome(T.metBrisk) } else if let leave = left.leave, time > leave {
            drop.comeHome(T.brisk)
            drop.track = left.at
        }
        trail.left[i] = left
        self[left.drop] = drop
    }

    /// 돌아올 때가 되면 가까운 것부터 잇달아 떠나게 한다.
    private mutating func callTrail() {
        typealias T = Tuning.Trail
        guard !trail.isCalled, !trail.left.isEmpty, trail.left.allSatisfy({ $0.free > T.settled || self[$0.drop].isReturning }) else { return }
        let longest = trail.left.reduce(0) { max($0, $1.free) }
        guard longest > trail.stay || trail.slowed > T.slowFor && longest > T.slowStay || !trail.isOn && longest > T.freeStay else { return }
        trail.isCalled = true
        trail.stay = dice.between(T.stay.0, T.stay.1)
        var leave = time
        let nearest = trail.left.indices.sorted { (-trail.left[$0].at, trail.left[$0].age) < (-trail.left[$1].at, trail.left[$1].age) }
        for i in nearest where !self[trail.left[i].drop].isReturning {
            trail.left[i].leave = leave
            leave += dice.between(T.apart.0, T.apart.1)
        }
    }
}
