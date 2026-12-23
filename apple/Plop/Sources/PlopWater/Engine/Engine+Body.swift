import Foundation

/// 큰 물방울: 숨, 힘, 크기, 자리, 모양.
nonisolated extension Engine {
    mutating func breathe() {
        typealias B = Tuning.Breath
        pace = (1 + B.pace * drift(time * 0.9, 7)) * tempo
        let breath = sin(time * B.rate + B.sway * sin(time * B.rate))
        wish.size += B.swell * breath
        wish.offset.y -= B.rise * breath
        stretch(B.long * breath)
        wish.shape.long[0] += B.stir * drift(time, 1)
        wish.shape.long[1] += B.stir * drift(time, 2)
        wish.shape.heavy[0] += B.lean * drift(time * 1.3, 3)
        wish.shape.heavy[1] += B.lean * drift(time * 1.3, 4)
        wish.gloss += B.gloss * Point(drift(time * 0.6, 5), drift(time * 0.6, 6))
        wish.size += B.voice * voice
    }

    // MARK: 몸짓이 쓰는 말. 방향은 각도로, 안 주면 위아래.

    mutating func stretch(_ a: Double, _ g: Double = .pi / 2) { wish.shape.stretch(a, Point(angle: g)) }
    mutating func tip(_ a: Double, _ g: Double = .pi / 2) { wish.shape.tip(a, g) }
    /// 그쪽으로 몸이 쏠린다.
    mutating func lean(_ a: Double, _ g: Double) { tip(a * 0.42, g); stretch(a * 1.25, g) }
    mutating func kick(_ a: Double, _ g: Double = .pi / 2) { kicks.stretch(a, Point(angle: g)) }
    mutating func kickTip(_ a: Double, _ g: Double) { kicks.tip(a, g) }
    mutating func kickDeep(_ a: Double) { kicks.stretchDeep(a) }
    mutating func push(_ x: Double, _ y: Double) { pushes += Point(x, y) }
    mutating func press(_ x: Double, _ y: Double, _ depth: Double, _ width: Double) { ripples.press(Point(x, y), depth: depth, width: width) }

    /// 퐁: 눌린 자리가 두 번 되솟는다.
    mutating func plop(_ x: Double, _ y: Double, _ depth: Double, _ width: Double, isSilent: Bool = false) {
        if !isSilent { feel(.tap, depth / 16, body.at, body.radius) }
        press(x, y, depth, width)
        also(.echo(Point(x, y), depth: depth, width: width))
    }

    /// 작은 방울이 들어온 순간: 들어온 쪽으로 밀리고 눌렸다가, 물결이 반대편까지 건너간다.
    mutating func bump(toward way: Point, _ strength: Double) {
        typealias B = Tuning.Bump
        let s = strength / (1 + B.crowd * shocked), far = way.length, to = far > 0 ? way / far : way, g = to.angle
        shocked += s
        kick(-B.squash * s, g)
        kickTip(-B.tip * s, g)
        push(to.x * B.push * s, to.y * B.push * s)
        plop(-to.x * B.ripple.at, -to.y * B.ripple.at, min(B.ripple.most, B.ripple.depth * s), B.ripple.width, isSilent: true)
    }

    /// 때를 알린다. 같은 일이 잇달아 겹치면 한 번만.
    mutating func feel(_ cue: Cue, _ strength: Double, _ at: Point, _ radius: Double) {
        guard time - heard[cue.rawValue] >= 0.06 else { return }
        heard[cue.rawValue] = time
        news.append(.felt(cue, strength: strength.capped, at: at, radius: radius))
    }

    // MARK: 한 걸음

    mutating func soak() {
        let push = Tuning.dt / Tuning.Force.push, kick = Tuning.dt / Tuning.Force.kick
        body.speed += pushes * push
        body.sinking += pushDeep * push
        pushes *= 1 - push
        pushDeep *= 1 - push
        body.wobble.long += kicks.long * kick
        body.wobble.heavy += kicks.heavy * kick
        kicks.long *= 1 - kick
        kicks.heavy *= 1 - kick
        shocked *= 1 - Tuning.Force.fade * Tuning.dt
    }

    /// 나간 물만큼 줄고, 돌아온 만큼만 다시 차오른다.
    mutating func grow() {
        typealias B = Tuning.Body
        var left = 1.0, away = 0.0, out = 0.0
        for drop in drops where drop.isOurs && !drop.isGuest {
            left -= drop.amount
            out += drop.amount
            away += drop.amount * (((drop.at - body.at).length / stage.rest - B.awayFrom) / B.awayOver).eased
        }
        let isGiving = wish.share < share
        let goal = isGiving ? wish.share : max(share, min(wish.share, out > 0 ? 1 - away / out : 1))
        share += (goal - share) * Tuning.dt * (isGiving ? B.give : B.refill)
        let radius = body.isHidden ? 0 : stage.rest * wish.size * share * max(0, left).squareRoot()
        body.growth += (B.growPull * (radius - body.radius) - B.growDrag * body.growth) * Tuning.dt
        body.radius = max(0, body.radius + body.growth * Tuning.dt)
        if body.radius == 0 { body.growth = max(0, body.growth) }
    }

    mutating func move() {
        typealias S = Tuning.Slosh
        let force = wish.pull * (center + wish.offset - body.at) - wish.drag * body.speed
        let deep = wish.pull * (wish.depth - body.depth) - wish.drag * body.sinking
        body.speed += force * Tuning.dt
        body.sinking += deep * Tuning.dt
        body.at += body.speed * Tuning.dt
        body.depth += body.sinking * Tuning.dt
        // 몸이 서면 속은 더 가고, 몸이 가면 속은 남는다.
        sloshing += (-force * S.shove - S.pull * slosh - S.drag * sloshing) * Tuning.dt
        slosh += sloshing * Tuning.dt
    }

    mutating func bend() {
        typealias B = Tuning.Body
        typealias S = Tuning.Shape
        let speed = body.speed.length
        if speed > B.still { wish.shape.stretch(min(B.runMost, speed * B.runStretch), body.speed / speed) }
        let lag = min(Tuning.Slosh.most, slosh.length)
        if lag > B.least {
            tip(Tuning.Slosh.tip * lag, slosh.angle)
            wish.gloss += Tuning.Slosh.gloss * lag * Point(angle: slosh.angle)
        }
        let tug = min(1, lure.length)
        if tug > B.least {
            tip(B.lureTip * tug, lure.angle)
            stretch(B.lureStretch * tug, lure.angle)
        }
        lure = .zero
        // 물은 늘어나거나 눌린 채로 머물지 않는다. 움직이는 순간에만 늘어난다.
        kept.long += (wish.shape.long - kept.long) * Tuning.dt / S.relax
        kept.heavy += (wish.shape.heavy - kept.heavy) * Tuning.dt / S.relax
        let long = (wish.shape.long - S.relaxed * kept.long).resisted(from: S.wishLong.0, to: S.wishLong.1)
        let heavy = (wish.shape.heavy - S.relaxed * kept.heavy).resisted(from: S.wishHeavy.0, to: S.wishHeavy.1)
        wobble(toward: long, heavy)
    }

    private mutating func wobble(toward long: SIMD8<Double>, _ heavy: SIMD4<Double>) {
        typealias S = Tuning.Shape
        func size(_ v: SIMD8<Double>) -> Double { (v * v).sum().squareRoot() }
        func slack(_ size: Double) -> Double { 1 - S.slack * min(1, size / S.slackAt) }
        let dt = Tuning.dt
        let quick = min(S.quickMost, pow(Tuning.size / max(body.radius, S.quickFrom), S.quickPower) * (stage.rest / Tuning.size))
        let far = size(body.shape.long), tipped = (body.shape.heavy * body.shape.heavy).sum().squareRoot()

        let longRate = S.longRate * quick, longDrag = (S.longDrag + S.longThick * far) * wish.thickness
        body.wobble.long += (longRate * longRate * slack(far) * (long - body.shape.long) - 2 * longDrag * longRate * body.wobble.long) * dt
        body.shape.long = (body.shape.long + body.wobble.long * dt).resisted(from: S.long.0, to: S.long.1)

        let heavyRate = S.heavyRate * quick, heavyDrag = (S.heavyDrag + S.heavyThick * tipped) * wish.thickness
        body.wobble.heavy += (heavyRate * heavyRate * slack(tipped * S.heavySlack) * (heavy - body.shape.heavy) - 2 * heavyDrag * heavyRate * body.wobble.heavy) * dt
        body.shape.heavy = (body.shape.heavy + body.wobble.heavy * dt).resisted(from: S.heavy.0, to: S.heavy.1)

        body.swell = Shape.swell(body.shape.long)
    }
}
