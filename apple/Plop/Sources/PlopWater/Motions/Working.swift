import Foundation

/// 고민하는 고리와 일하는 꼬리물기.
///
/// 고리는 방울 일곱이 이어졌다 떨어졌다 하며 돈다. 꼬리물기는 앞이 크고 뒤로 갈수록 작은 여섯이 앞에서부터 한 쌍씩 붙었다 떨어진다.
/// 하나에서 다른 하나로 넘어갈 때는 모였다 다시 펴지 않는다. 돌던 그대로 앞머리가 고리의 끝 방울을 삼키고, 벌어진 자리가 앞뒤가 된다. 거꾸로도 같은 길을 되짚는다.
nonisolated extension Engine {
    private static let ring = [0.33, 0.25, 0.3, 0.21, 0.31, 0.23, 0.27]
    private static let ringStep = 2 * Double.pi * 0.84 / 6, ringGap = 2 * Double.pi - ringStep * 6
    /// 크기는 들쭉날쭉하되 꼬리로 갈수록 작다. 뒤의 값은 앞머리에서 떨어진 각도(크기에 맞춰 틈이 고르게).
    private static let chain = [0.345, 0.27, 0.315, 0.215, 0.255, 0.165]
    private static let behind = chain.indices.dropFirst().reduce(into: [0.0]) { $0.append($0[$1 - 1] + (chain[$1 - 1] + chain[$1]) / 0.88 + 0.23) }
    /// 꼬리물기로 넘어가며 앞머리가 나아가는 만큼과, 다 넘어가는 데 드는 초.
    private static let lead = 0.62, crossing = 1.9

    /// isPondering 이면 고리, 아니면 꼬리물기. 도는 도중에 바뀌면 이어서 넘어가고, isWorking 이 거짓이 되면 스스로 한 덩이로 모인다.
    mutating func chase(_ c: inout Cursor) -> Bool {
        if c.once() { startTurning() }
        if c.looping(while: isWorking, atLeast: 0.6) != nil {
            turning.time += Tuning.dt
            turning.opened = min(1, turning.time / (turning.startedAsChain ? 1.15 : 0.55))
            turn(open: turning.opened)
            return false
        }
        // 다 펴지기 전에 그쳐도 편 만큼에서 이어 모인다.
        let opened = turning.opened, length = c.note((isRushed ? 0.55 : 0.95) * (0.35 + 0.65 * opened))
        if let (u, _) = c.during(length) {
            turning.time += Tuning.dt
            turn(open: opened * (1 - 0.999 * u))
            return false
        }
        if c.once() {
            for (i, id) in turning.drops.enumerated() {
                self[id].hasBumped = i > 0
                self[id].jolt = 0.35
                self[id].comeHome(1.15)
            }
        }
        return gather(&c) && settles(&c, 0.35)
    }

    private mutating func startTurning() {
        let isChain = !isPondering, way = dice.side(), look = looks.draw(isChain: isChain, way: way, at: 0, &dice)
        turning = Turning(startedAsChain: isChain, isChain: isChain, way: way, over: isChain ? Self.crossing : 0, beat: isChain ? 0 : -1.05)
        turning.looks = [(look, 0, 0)]
        turning.stay = dice.between(11, 15)
        turning.axis = abs(look.facing(at: 0).x) < 0.9 ? [1, 0, 0] : [0, 1, 0]
        turning.angle = dice.between(0, 2 * .pi)
        (turning.speed, turning.width, turning.size) = (look.speed(at: 0), look.width, look.size)
        turning.drops = (isChain ? Self.chain : Self.ring).map { size in
            send(size * size * 0.09, from: body.at, flow: isChain ? 8 : 30) { $0.isOrbiting = true; $0.calm = 0.3 }
        }
    }

    private mutating func turn(open: Double) {
        if isWorking { follow() }
        let axes = turning.advance(), isGrowing = open >= turning.widest, e = open.eased
        let gone = ((turning.over - 0.80) / 0.70).eased
        keepLastDrop(gone)
        // 벌어지기 전에 가운데가 모두 방울로 나뉜다. 한가운데 작은 점이 남았다 제자리에서 사라지지 않게.
        wish.share = turning.startedAsChain ? 1 - ((open - 0.10) / 0.60).eased : max(0, 1 - 1.05 * e) * (1 - ((e - 0.22) / 0.38).eased)
        if isGrowing {
            if turning.opened < 1 { body.radius *= 1 - Tuning.dt * (turning.startedAsChain ? 40 * ((open - 0.52) / 0.14).eased : 46 * ((e - 0.60) / 0.25).eased) }
            turning.widest = open
        }
        var ahead = 0.0
        for (i, id) in turning.drops.enumerated() {
            place(i, id, open, gone, axes, &ahead, isGrowing: isGrowing)
        }
    }

    /// 고민과 일이 바뀌면 다른 각도로 돌아가며 넘어간다. 오래 돌면 그대로 돌면서 각도만 바뀐다.
    private mutating func follow() {
        if turning.isChain == isPondering, turning.time > (isPondering ? 1.3 : 0.95) {
            turning.isChain.toggle()
            swing(over: turning.isChain ? 2.6 : 2.2)
        }
        turning.over = (turning.over + (turning.isChain ? Tuning.dt : -Tuning.dt)).held(0, Self.crossing)
        if turning.isChain, turning.over > 1.75 { turning.beat += Tuning.dt / 1.30 }
        if !turning.isChain, turning.over <= 0 { turning.beat = -1.05 }
        turning.held += Tuning.dt
        if turning.held > turning.stay { swing(over: 5.5) }
    }
    private mutating func swing(over length: Double) {
        turning.swing(to: looks.draw(isChain: turning.isChain, way: turning.way, at: turning.time, &dice), over: length)
        turning.stay = dice.between(11, 15)
    }

    /// 고리의 끝 방울은 앞머리에 다 삼켜지면 없어지고, 고리로 돌아갈 때 앞머리에서 다시 나온다.
    private mutating func keepLastDrop(_ gone: Double) {
        if gone >= 1, turning.drops.count > 6 {
            if self[turning.drops[6]].amount < 0.0015 { remove(turning.drops.removeLast()) }
        } else if gone < 1, turning.drops.count < 7 {
            let head = self[turning.drops[0]]
            turning.drops.append(send(0.0001, from: head.at, speed: head.speed, flow: 30) { $0.isOrbiting = true; $0.calm = 0.3; $0.depth = head.depth })
        }
    }

    /// 방울 하나의 자리와 크기. ahead 는 앞 방울이 뒤로 다가간 만큼.
    private mutating func place(_ i: Int, _ id: Int, _ open: Double, _ gone: Double, _ axes: (SIMD3<Double>, SIMD3<Double>), _ ahead: inout Double, isGrowing: Bool) {
        let now = turning, n = Double(i), t = now.time, isLast = i == 6, isPure = now.startedAsChain && now.over >= Self.crossing
        // 꼬리물기에 가까운 만큼. 앞머리부터 차례로 넘어간다.
        let joined = (now.over / 1.55).eased, m = isPure ? 1 : isLast ? joined : ((now.over - 0.07 * n) / 1.7).eased, g = 1 - m
        let out = now.startedAsChain ? ((open - 0.035 * min(n, 5)) / 0.79).eased : open.eased
        let beat = now.beat > 0 ? now.beat.truncatingRemainder(dividingBy: 6.4) : now.beat, off = abs(beat - n)
        let pull = i < 5 ? m * 0.19 * (0.5 + 0.5 * cos(.pi * min(1, min(off, abs(6.4 - off)) / 1.05))) : 0
        let back = isLast ? joined.between(-Self.ringGap, -Self.lead) : m.between(n * Self.ringStep, Self.behind[i] - Self.lead)
        let sway = m * 0.03 * sin(1.05 * t + n * 1.9) + g * 0.14 * sin(1.6 * t + n * 2.1) * open.eased
        let a = now.angle + now.way * (ahead - back - pull + sway)
        ahead = pull
        let far = (m * (0.90 + 0.03 * sin(0.8 * t + n * 1.3)) + g * now.width * (0.8 + 0.07 * sin(1.1 * t + n * 1.3))) * stage.rest * out
        // 기울인 고리를 화면에 비춘다. 앞으로 올수록 조금 바깥에 보인다.
        let at = axes.0 * (cos(a) * far) + axes.1 * (sin(a) * far)
        if isGrowing {   // 모일 때는 크기를 줄이지 않는다.
            let size = Self.ring[i] * now.size * (0.3 + 0.7 * open.eased), last = Self.ring[6] * now.size, own = size * size
            let linked = isLast ? 0 : pow(Self.chain[i] * (now.startedAsChain ? out : 1), 2)
            self[id].goal = isLast ? own * (1 - gone) : i > 0 ? m.between(own, linked) : ((now.over - 1.1) / 0.8).eased.between(own + gone * last * last, linked)
        }
        self[id].flow = now.startedAsChain ? 8 : g.between(8, 30)
        self[id].go(center + Point(at.x, at.y) * (1 - at.z / Tuning.Drop.depth), depth: at.z, pull: g.between(110, 170), drag: g.between(18, 19))
    }
}
