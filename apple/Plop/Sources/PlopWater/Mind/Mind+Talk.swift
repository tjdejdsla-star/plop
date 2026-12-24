import Foundation

/// 말: 맡긴 글을 받고, 생각하고, 답을 내쉬었다 거둔다.
nonisolated extension Mind {
    struct Answer: Sendable, Equatable {
        let id: Int
        var letters: Int
        /// 손으로 꺼낸 답은 다시 누를 때까지 둔다.
        var isPinned = false
        /// 아직 쓰이는 중이다. 다 쓰인 뒤부터 읽는 시간을 센다.
        var isGrowing = false
        /// 다 읽을 만큼 보이는 시간.
        var stay: Double { min(60, max(7, 2 + 0.15 * Double(letters))) }
    }
    enum Saying: Sendable, Equatable {
        case nothing
        /// 화면이 글을 놓기를 기다린다.
        case placing(Answer, since: Double)
        case pouring(Answer, since: Double)
        /// 말풍선이 보인다. read 는 다 보인 뒤 읽은 시간.
        case shown(Answer, read: Double)
        case closing(Answer, isQuiet: Bool)
        case taking(drop: Int, since: Double, isQuiet: Bool)
    }

    /// 화면이 글을 놓아야 할 답.
    var answer: Answer? {
        switch saying {
        case .placing(let answer, _), .pouring(let answer, _), .shown(let answer, _), .closing(let answer, _): answer
        case .nothing, .taking: nil
        }
    }

    /// 소리와 촉감이 붙는 때. 답이 나오고 들어가는 것은 손으로 부른 일이라 쉬는 중으로 치지 않는다.
    var scene: Situation {
        switch saying {
        case .pouring: .splitting
        case .taking(_, _, let isQuiet): isQuiet ? .idle : .sending
        default: water.situation
        }
    }
    var isTalking: Bool {
        switch saying {
        case .pouring: true
        case .taking(_, _, let isQuiet): !isQuiet
        default: false
        }
    }

    // MARK: 맡기기

    /// letters 는 글자들이 글 칸에 놓여 있던 자리.
    mutating func sent(_ letters: [Letters.Letter]) {
        stopHearing()
        takeBack(isQuiet: true)
        guard isHere, !isBusy else { return }
        self.letters = Letters(letters, top: water.stage.fieldTop, home: water.stage.home.x)
        felt.append(.sent)
    }

    mutating func gatherLetters() {
        guard var now = letters else { return }
        guard now.step() else { letters = now; return }
        letters = nil
        water.letter = (now.at, max(now.radius, 6))
        felt.append(.hand(0.28))
        if let gesture = decks.draw(.sending, &water.dice) { begin(gesture) }
    }

    /// 하고 있는 일이 있고, 내 차례도 아니고, 글을 쓰고 있지도 않다.
    private var isAtWork: Bool { hasWork ?? !rows.wanted.isEmpty && !isAsking && water.ear.kind == nil && time - lastKey > 4 }

    /// 맡긴 말이 스민 뒤에도 답이 없으면 고리로, 일이 도는 동안은 꼬리물기로 돈다. 고민이 끝나고 일이 되면 돌던 그대로 이어진다.
    mutating func think() {
        guard isThinking || isAtWork, letters == nil, next == nil, saying == .nothing, rows.isStill, grip == nil else {
            thought = 0
            water.isWorking = false
            return
        }
        guard !isBusy || doing == .chase else { return }
        water.isPondering = isThinking
        thought += Tuning.dt
        if thought >= 0.55, water.act?.gesture != .chase { begin(.chase) }
    }

    // MARK: 답

    /// 답이 왔다. 앞의 답이 보이면 먼저 거두고 내쉰다.
    mutating func breatheOut(_ answer: Answer) {
        takeBack(isQuiet: true)
        kept = nil
        next = (answer, time)
    }

    /// 쓰이는 중인 답의 글이 늘었다. 기다리든 나오는 중이든 보이든, 있는 자리에서 고친다. 넓이는 놓인 글을 따라 저절로 는다.
    mutating func grow(_ id: Int, letters: Int, isDone: Bool) {
        func grown(_ answer: Answer) -> Answer {
            guard answer.id == id else { return answer }
            var new = answer
            (new.letters, new.isGrowing) = (letters, !isDone)
            return new
        }
        kept = kept.map(grown)
        next = next.map { (grown($0.answer), $0.since) }
        switch saying {
        case .placing(let answer, let since): saying = .placing(grown(answer), since: since)
        case .pouring(let answer, let since): saying = .pouring(grown(answer), since: since)
        case .shown(let answer, let read): saying = .shown(grown(answer), read: read)
        case .nothing, .closing, .taking: break
        }
    }

    /// 보이는 답을 거둔다.
    mutating func takeBack(isQuiet: Bool) {
        switch saying {
        case .shown(let answer, _):
            bubble?.close(isHurried: false)
            saying = .closing(answer, isQuiet: isQuiet)
            water.also(.inhale)
        case .placing, .pouring: saying = .nothing
        case .nothing, .closing, .taking: break
        }
    }

    mutating func converse() {
        if let plot { bubble?.plot = plot }
        switch saying {
        case .nothing:
            guard let (answer, since) = next, letters == nil, water.act?.gesture.situation != .sending, isWhole(since: since) else { return }
            next = nil
            plot = nil
            saying = .placing(answer, since: time)
        case .placing(let answer, let since):
            if let plot, plot.size.y > 4 { pour(answer, plot) } else if time - since > 1 { saying = .nothing; kept = answer }
        case .pouring(let answer, let since):
            if let plot { water.mouth.at = Bubble.mouth(of: plot, radius: water.mouth.radius) }
            if time - since > 2.4 { open(answer) }
        case .shown(let answer, let read): show(answer, read)
        case .closing(_, let isQuiet): receiveBubble(isQuiet)
        case .taking(let drop, let since, _):
            guard !water.isOut(drop) || time - since > 1.8 else { return }
            saying = .nothing
            nextAt = time + water.dice.between(3.5, 8)
        }
    }

    private mutating func pour(_ answer: Answer, _ plot: Bubble.Plot) {
        let radius = Bubble.bead(for: plot, rest: water.stage.rest, &water.dice)
        water.mouth = (Bubble.mouth(of: plot, radius: radius), radius)
        water.speak(decks.speeches.draw(&water.dice) ?? .flow)
        saying = .pouring(answer, since: time)
        felt.append(.scene(scene))
    }
    /// 방울이 앉았다. 그 자리에서 말풍선으로 퍼진다.
    mutating func spread(_ drop: Int) {
        guard case .pouring(let answer, _) = saying else { water[drop].comeHome(); return }
        water.remove(drop)
        open(answer)
    }
    private mutating func open(_ answer: Answer) {
        bubble = Bubble(plot ?? Bubble.Plot(), bead: water.mouth.radius)
        felt.append(.opened)
        saying = .shown(answer, read: 0)
    }

    private mutating func show(_ answer: Answer, _ read: Double) {
        bubble?.step()
        guard !isRead else { return saying = .shown(answer, read: 0) }
        guard !answer.isPinned, !answer.isGrowing, bubble?.isOpen == true, time - lastKey > 1 else { return }
        let long = answer.stay, now = read + Tuning.dt
        saying = .shown(answer, read: now)
        // 거두기 조금 앞서 고개를 숙여 알린다.
        if read < long - Self.warning, now >= long - Self.warning, !water.hasDropsOut { water.also(.nod(0.8, slow: 1)) }
        if now >= long { takeBack(isQuiet: true) }
    }
    /// 거두기 직전의 알림. 말풍선 아래의 한 줄이 먼저 옅어지고 가장자리가 일렁인다.
    private static let warning = 0.35
    var isLeaving: Bool {
        guard case .shown(let answer, let read) = saying, !isRead, !answer.isPinned, !answer.isGrowing else { return false }
        return read >= answer.stay - Self.warning
    }
    /// 보고 있지 않은 동안 흐른 시간. 거둘 때가 지난 말은 움직임 없이 거둔다: 돌아왔을 때 잠깐 보였다 사라지지 않게.
    mutating func passed(_ seconds: Double) {
        guard case .shown(let answer, let read) = saying, !isRead, !answer.isPinned, !answer.isGrowing else { return }
        guard read + seconds >= answer.stay else { return saying = .shown(answer, read: read + seconds) }
        (bubble, saying) = (nil, .nothing)
    }

    private mutating func receiveBubble(_ isQuiet: Bool) {
        guard let bead = bubble?.gather(toward: water.body) else { return }
        bubble = nil
        let kind = isQuiet ? .plain : decks.returns.draw(&water.dice) ?? .plain
        let drop = water.take(kind, from: bead.at, radius: bead.radius, speed: bead.speed, jolt: isQuiet ? 0.5 : 0.9)
        saying = .taking(drop: drop, since: time, isQuiet: isQuiet)
        felt.append(.scene(scene))
    }

    // MARK: 듣기

    /// 글 칸에 글자가 들어왔다. 잠깐 쉬었거나 여섯 자째면 한 낱말이 끝난 것으로 본다.
    mutating func heard() {
        guard isHere, !isBusy, water.reaction == nil, grip == nil else { return }
        let isWord = time - lastKey > 0.45 || keys >= 5
        keys = isWord ? 0 : keys + 1
        lastKey = time
        // 돌던 방울이 모인 뒤부터 듣는다.
        guard water.act?.gesture != .chase else { water.isRushed = true; return }
        if water.ear.kind == nil, let kind = decks.ears.draw(&water.dice) {
            water.act = nil
            water.releasePoses()
            water.startHearing(kind)
        }
        water.hearLetter(isSpace: isWord)
    }
    mutating func endHearing(after rest: Double) {
        if water.ear.kind != nil, time - lastKey > rest { stopHearing() }
    }
    mutating func stopHearing() {
        guard water.ear.kind != nil else { return }
        water.stopHearing()
        nextAt = time + 4
    }
}
