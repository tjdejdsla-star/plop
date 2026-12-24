import Foundation

/// 무슨 일이 있었는지 듣고 몸짓을 고른다. 화면도 시계도 모른다: 길이는 엔진 단위, 시간은 엔진의 시간이다.
nonisolated struct Mind: Sendable {
    var water: Engine
    var decks = Decks()

    // 화면이 바라는 것.
    /// 물방울이 보여야 하는 화면이다. 거짓이 되면 제자리에서 스러진다.
    var isWanted = false
    /// 잠깐 다녀왔다. 바로 차오른다.
    var isBrief = false
    /// 나타나는 몸짓 없이 처음부터 제자리에 있다.
    var isSettled = false
    /// 위에서 떨어지며 나타나도 되는 기기.
    var canFall = false
    var isThinking = false
    /// 답을 만지거나 읽는 중이다. 저절로 거두지 않는다.
    var isRead = false
    var isAsking = false { didSet { if isAsking, !oldValue { nextAt = min(nextAt, water.time + 0.3) } } }

    /// 도는 일이 있나. 말하지 않으면 줄이 있는 동안 그렇다.
    var hasWork: Bool?

    // 지금.
    private(set) var presence = Presence.gone
    /// 저절로 나오는 다음 몸짓의 때.
    var nextAt = 4.0
    /// 소리와 촉감이 될 일. 바깥이 읽어 가고 비운다.
    var felt: [Felt] = []
    var letters: Letters?, thought = 0.0
    var saying = Saying.nothing, bubble: Bubble?, plot: Bubble.Plot?
    /// 곧 내쉴 답(온 때와 함께)과, 누를 때까지 품고 있는 답.
    var next: (answer: Answer, since: Double)?, kept: Answer?
    var rows = Rows()
    var grip: Grip?
    var lastKey = -10.0, keys = 0

    enum Presence: Sendable, Equatable { case gone, here, leaving(since: Double) }
    /// 소리와 촉감이 붙는 일.
    enum Felt: Sendable, Equatable {
        /// 새 몸짓이 시작됐다.
        case scene(Situation)
        /// 물이 끊기고 붙고 앉았다. radius 는 큰 물방울이 62 일 때로 맞춘 값이고, isTalking 은 답이 드나드는 중이라는 뜻.
        case cue(Cue, strength: Double, at: Point, radius: Double, scene: Situation, isTalking: Bool)
        /// 톡 쳐서 나온 몸짓.
        case tapped(Gesture)
        /// 손이 닿거나 떨어졌다.
        case hand(Double)
        /// 글이 떠났다. 답이 퍼지기 시작했다.
        case sent, opened
    }

    init(seed: Int) {
        water = Engine(seed: seed)
        water.rest(at: water.stage.home, radius: 0)
        felt.reserveCapacity(16)
    }

    var time: Double { water.time }
    var isHere: Bool { presence == .here }
    var doing: Gesture? { (water.reaction ?? water.act)?.gesture }
    /// 도중에 그치면 이야기가 끊기는 몸짓을 하는 중이다. 일하는 꼬리물기는 언제 그쳐도 된다.
    var isBusy: Bool {
        guard letters == nil, let now = water.act?.gesture else { return letters != nil }
        guard now != .chase else { return isThinking }
        return now.situation != .idle && now.situation != .asking
    }

    /// 1/240초 나아간다.
    mutating func step() {
        attend()
        guard presence != .gone else { return }
        water.step()
        listen()
        guard isHere else { flee(); return }
        gatherLetters()
        converse()
        tendRows()
        think()
        endHearing(after: 4)
        idle()
    }

    /// 몸짓 하나를 시작한다.
    mutating func begin(_ gesture: Gesture, tempo: Double = 1) {
        water.isWorking = gesture == .chase
        water.isRushed = false
        water.tempo = tempo
        water.begin(gesture)
    }

    /// 돌던 방울이 모여 몸이 거의 다 차기를 기다린다. 너무 오래는 기다리지 않는다.
    mutating func isWhole(since start: Double) -> Bool {
        guard water.body.radius < water.stage.rest * 0.72, time - start < 1.6 else { return true }
        water.isRushed = true
        water.isWorking = false
        return false
    }

    private mutating func listen() {
        for i in water.news.indices {
            switch water.news[i] {
            case .felt(let cue, let strength, let at, let radius):
                let size = radius * Tuning.size / water.stage.rest
                felt.append(.cue(cue, strength: strength, at: at, radius: size, scene: scene, isTalking: isTalking))
            case .ended(let gesture):
                water.tempo = 1
                nextAt = time + water.dice.between(3.5, 8)
                if gesture.situation == .sending { thought = 0 }
            case .poured(let drop): spread(drop)
            case .began(let gesture): if gesture.situation != .touching { felt.append(.scene(gesture.situation)) }
            case .seated, .joined: break
            }
        }
        water.news.removeAll(keepingCapacity: true)
    }

    private mutating func idle() {
        guard water.act == nil, letters == nil, next == nil, saying == .nothing, water.ear.kind == nil, !isThinking,
              time > nextAt, water.isQuiet, let gesture = decks.draw(isAsking ? .asking : .idle, &water.dice) else { return }
        begin(gesture)
    }

    // MARK: 나타나고 떠나기

    /// 떠날 때 남은 크기(0~1).
    var part: Double {
        switch presence {
        case .gone: return 0
        case .here: return 1
        case .leaving(let since):
            let t = time - since, bead = 5.06 / water.stage.rest
            guard t < 0.11 else { let u = ((t - 0.11) / 0.05).capped; return bead * (1 - u * u) }
            let u = t / 0.11
            return 1 + (bead - 1) * u * u * (1.5 - 0.5 * u)
        }
    }

    private mutating func attend() {
        switch presence {
        case .gone:
            guard isWanted else { return }
            water.rest(at: water.stage.home, radius: isSettled ? water.stage.rest : 0)
            presence = .here
            guard !isSettled else { isSettled = false; return }
            let gesture = isBrief || !canFall ? .arriveSwell : decks.draw(.arriving, &water.dice)
            begin(gesture ?? .arriveSwell, tempo: isBrief ? 4 : 1)
        case .here:
            guard !isWanted else { return }
            presence = .leaving(since: time)
            stopHearing()
            letters = nil
            grip = nil
            bubble?.close(isHurried: true)
        case .leaving(let since):
            guard time - since >= 0.16 else { return }
            settle()
            water.rest(at: water.stage.home, radius: 0)
            presence = .gone
        }
    }
    private mutating func flee() {
        if bubble?.gather(toward: water.body) != nil { bubble = nil }
    }

    /// 하던 일을 움직임 없이 매듭짓는다.
    private mutating func settle() {
        if case .placing(let answer, _) = saying { kept = answer }
        if case .pouring(let answer, _) = saying { kept = answer }
        saying = .nothing
        bubble = nil
        rows.settle()
    }

    /// 움직임을 줄인 화면. 시간이 흐르지 않는다: 물방울은 가만히 있고 답은 바로 보이고 바로 걷힌다.
    mutating func stand() {
        rows.settle()
        letters = nil
        grip = nil
        if !isWanted || presence != .here { water.rest(at: water.stage.home, radius: isWanted ? water.stage.rest : 0) }
        presence = isWanted ? .here : .gone
        switch saying {
        case .placing(let answer, _), .pouring(let answer, _): saying = .shown(answer, read: 0)
        case .closing, .taking: saying = .nothing
        case .nothing, .shown: break
        }
        if isWanted, let answer = next?.answer { (saying, next, plot) = (.shown(answer, read: 0), nil, nil) }
        if case .shown = saying, let plot { bubble = Bubble(lying: plot) } else { bubble = nil }
    }
}
