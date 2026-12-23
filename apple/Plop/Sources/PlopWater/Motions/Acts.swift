import Foundation

/// 하는 중인 몸짓.
nonisolated struct Act: Sendable {
    let gesture: Gesture
    /// 앞뒤로 나와 있던 방울을 거두고, 끝에 남긴 쉼을 짧게 한다. 견주는 시험에서만 끈다.
    var isTidy = true
    var cursor = Cursor()
}

/// 몸짓과 나란히 도는 작은 움직임.
nonisolated struct Side: Sendable {
    let move: Move
    var cursor = Cursor()
    var isOver = false
    // 자세(pose)만 쓴다: 붙잡고 있는지, 언제부터인지, 지금 얼마나 들어와 있는지.
    var isHeld = true, since = 0.0, depth = 0.0, going = 0.0
}

nonisolated enum Move: Sendable {
    /// 눌린 자리가 되솟는다.
    case echo(Point, depth: Double, width: Double)
    /// 물결이 가라앉는다.
    case hush
    /// 손끝에 잠깐 붙었다 떨어진다.
    case cling(Double, way: Double, reach: Double)
    /// 방울을 따라 늘어났던 몸이 풀린다.
    case unpour(Double, way: Double)
    /// 돌아오는 길이 옆으로 휜다.
    case sway(Int, by: Double, over: Double)
    /// 갈라진 방울의 나들이.
    case stroll(Stroll)
    /// 다녀온 방울을 불러들인다.
    case callBack(Int, after: Double)
    /// 떨어져 닿아 납작해졌다 돌아온다.
    case flatten
    case nod(Double, slow: Double)
    case beat(Double, over: Double)
    /// 귀를 쫑긋 세운다.
    case perk
    /// 다 듣고 나서 톡 솟는다.
    case nudge
    case pose(Pose)
    /// 들어오는 방울 쪽으로 마중 나간다.
    case greet(Double)
    /// 말풍선이 될 방울을 흘려보낸다.
    case speak(Speech)
    /// 말풍선이 구슬로 모이는 동안 숨을 들이쉬고 받으러 다가간다.
    case inhale
}

/// 하는 동안 물을 살짝 바꿔 놓는 자세.
nonisolated enum Pose: Sendable { case doze, lean, near, hushed, perked }

nonisolated extension Engine {
    /// 나란히 도는 움직임을 더한다. 다음 걸음부터 돈다.
    mutating func also(_ move: Move) { nextSides.append(Side(move: move, since: time)) }
    /// 붙잡고 있던 자세를 놓는다. 스르르 풀린다.
    mutating func releasePoses() {
        for i in sides.indices { sides[i].isHeld = false }
        for i in nextSides.indices { nextSides[i].isHeld = false }
    }

    /// 하던 몸짓을 거두고 새 몸짓을 시작한다. 나와 있던 방울은 먼저 돌아온다.
    mutating func begin(_ gesture: Gesture) {
        situation = gesture.situation
        reaction = nil
        releasePoses()
        body.isHidden = body.isHidden && situation == .arriving
        for i in drops.indices where !drops[i].isOurs || drops[i].row != nil {
            let id = drops[i].id
            drops[i].row = nil
            if !rows.contains(where: { $0.drop == id }) { drops[i].isOurs = true }
        }
        if hasDropsOut { also(.hush) }
        act = Act(gesture: gesture)
    }

    /// 만졌을 때의 몸짓. 하던 몸짓은 잠깐 멈췄다가 이어진다.
    mutating func react(_ gesture: Gesture) {
        if reaction == nil { resumed = situation }
        situation = .touching
        reaction = Act(gesture: gesture)
    }

    /// 손, 몸짓, 나란히 도는 것들의 차례대로 한 걸음.
    mutating func live() {
        sides.append(contentsOf: nextSides)
        nextSides.removeAll(keepingCapacity: true)
        moveHand()
        if var now = reaction {
            let isOver = perform(&now)
            reaction = isOver ? nil : now
            if isOver { situation = resumed }
        } else if var now = act {
            act = perform(&now) ? nil : now
        }
        for i in sides.indices {
            var side = sides[i]
            side.cursor.open(tick: Tuning.dt * pace)
            side.isOver = run(&side)
            // 도는 사이에 자세를 놓았을 수 있다.
            side.isHeld = side.isHeld && sides[i].isHeld
            sides[i] = side
        }
        sides.removeAll(where: \.isOver)
    }

    /// 몸짓을 한 걸음 한다. 다 끝났으면 참.
    private mutating func perform(_ act: inout Act) -> Bool {
        let gesture = act.gesture
        act.cursor.open(tick: Tuning.dt * pace)
        if act.isTidy, gesture.situation != .touching, !gather(&act.cursor, isHurried: true) { return false }
        if act.cursor.once() { news.append(.began(gesture)) }
        guard play(gesture, &act.cursor) else { return false }
        if act.isTidy, gesture.situation != .touching, !gather(&act.cursor) { return false }
        news.append(.ended(gesture))
        return true
    }

    /// 나와 있는 방울을 모두 불러들인다. 끝내 못 들어온 것은 거둔다.
    mutating func gather(_ c: inout Cursor, isHurried: Bool = false) -> Bool {
        if c.once() {
            for i in drops.indices where drops[i].isOurs && !drops[i].isReturning {
                drops[i].isHurried = isHurried
                drops[i].comeHome()
            }
        }
        if c.holding(while: hasDropsOut, atMost: 3) != nil { return false }
        if c.once() { drops.removeAll(where: \.isOurs) }
        return true
    }

    /// 몸짓 끝의 쉼. 이어지는 일이 있을 수 있는 몸짓은 짧게 쉰다. 출렁임은 물이 스스로 마저 잦아든다.
    mutating func settles(_ c: inout Cursor, _ length: Double) -> Bool {
        let isShort = act?.isTidy ?? false && situation != .idle && situation != .asking && situation != .touching
        return !c.waits(isShort ? min(length, 0.5) : length)
    }

    private mutating func play(_ gesture: Gesture, _ c: inout Cursor) -> Bool {
        switch gesture {
        case .chase: chase(&c)
        case .drowse: drowse(&c)
        case .ripple: rippleAlone(&c)
        case .shake: shake(&c)
        case .purr: purr(&c)
        case .dream: dream(&c)
        case .knock: knock(&c)
        case .beckon: beckon(&c)
        case .sendStraight: sendStraight(&c)
        case .sendShy: sendShy(&c)
        case .sendMeet: sendMeet(&c)
        case .sendSoak: sendSoak(&c)
        case .sendCurve: sendCurve(&c)
        case .sendDraw: sendDraw(&c)
        case .sendGulp: sendGulp(&c)
        case .sendKiss: sendKiss(&c)
        case .splitPlain: splitPlain(&c)
        case .splitHop: splitHop(&c)
        case .splitTrickle: splitTrickle(&c)
        case .splitBelow: splitBelow(&c)
        case .splitFarewell: splitFarewell(&c)
        case .hug: hug(&c)
        case .hugNod: hugNod(&c)
        case .hugTight: hugTight(&c)
        case .hugPeck: hugPeck(&c)
        case .hugClap: hugClap(&c)
        case .burstPair: burst(&c, .side, 2)
        case .burstWide: burst(&c, .around, 2)
        case .burstLate: burst(&c, .late, 2)
        case .burstOne: burst(&c, .side, 1)
        case .touchRipple: touchRipple(&c)
        case .touchTickle: touchTickle(&c)
        case .touchBounce: touchBounce(&c)
        case .touchSpread: touchSpread(&c)
        case .arriveSwell: arriveSwell(&c)
        case .arriveDrop: arriveDrop(&c)
        case .arriveEaves: arriveEaves(&c)
        }
    }

    /// 나란히 도는 움직임을 한 걸음 한다. 끝났으면 참.
    private mutating func run(_ side: inout Side) -> Bool {
        switch side.move {
        case .echo(let at, let depth, let width): echo(&side.cursor, at, depth, width)
        case .hush: hush(&side.cursor)
        case .cling(let force, let way, let reach): cling(&side.cursor, force, way, reach)
        case .unpour(let pull, let way): unpour(&side.cursor, pull, way)
        case .sway(let drop, let push, let length): sway(&side.cursor, drop, push, length)
        case .stroll(let stroll): walk(&side.cursor, stroll)
        case .callBack(let drop, let after): callBack(&side.cursor, drop, after)
        case .flatten: flatten(&side.cursor)
        case .nod(let depth, let slow): nod(&side.cursor, depth, slow)
        case .beat(let size, let length): beat(&side.cursor, size, length)
        case .perk: perk(&side.cursor)
        case .nudge: nudge(&side.cursor)
        case .pose(let pose): hold(&side, pose)
        case .greet(let way): greet(&side.cursor, way)
        case .speak(let speech): speak(&side.cursor, speech)
        case .inhale: inhale(&side.cursor)
        }
    }
}
