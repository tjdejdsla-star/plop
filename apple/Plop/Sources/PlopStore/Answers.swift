import Foundation
import PlopData

/// 내 차례에 답하기. 홈이든 스레드든 메뉴 막대든 카드는 이 손들만 쓴다.
extension Plop {
    /// 카드의 단추를 누른다. 화면이 해야 할 일(쓰는 칸 열기, 폰의 앱 열기)은 돌려준다.
    @discardableResult
    public func press(_ act: Need.Act, on turn: Turn) -> Need.Act.Move? {
        guard case .call(let call) = act.move else { return act.move }
        // 으뜸 단추와 고르기만 반갑다. 안 하겠다는 답에는 로고가 가만히 있는다
        let isGood = turn.need.isChoice || act.id == turn.need.acts.first?.id
        let words = Self.said(act, on: turn.need)
        if let delay = act.delay { hold(call, delay, turn, words, isGood) } else { answer(call, turn, words, isGood) }
        return nil
    }

    /// 카드 안의 한 줄로 답한다.
    public func write(_ text: String, to turn: Turn) {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let call = turn.need.write?.call(text) else { return }
        answer(call, turn, say("답장 전송"), true)
    }

    /// X. 답하지 않고 내 차례에서 뺀다. 되돌릴 수 있다.
    public func close(_ turn: Turn) {
        guard let close = turn.need.close else { return }
        let gone = remove(turn, then: .rest)
        act(close.call, saying: say("내 차례에서 뺐어요"), undo: close.undo, refresh: refresh(turn)) { gone($0 != nil) }
    }

    /// 5초가 지나기 전에 거둔다. 카드가 그 자리에 돌아온다.
    public func takeBack(_ turn: Turn) {
        guard let undo = turn.need.hold?.undo else { return }
        act(undo, set(hold: nil, on: turn))
    }

    /// 보이는 것 가운데 묶어도 되는 것을 이번 한 번씩만 허용한다.
    public func onceAll(_ turns: [Turn]) {
        let turns = turns.filter { $0.need.isBatch && $0.need.ask != nil }
        guard !turns.isEmpty else { return }
        let gone = turns.map { (ask: $0.need.ask, cover: remove($0, then: .working)) }
        act(API.answer(asks: turns.compactMap(\.need.ask), allow: true)) { [weak self] echo in
            // 그 사이 다른 데서 답했거나 묶을 수 없는 것은 본체가 빼고 답한다. 그것은 도로 보인다
            let done = echo.map { $0.decided ?? turns.compactMap(\.need.ask) } ?? []
            for (ask, cover) in gone { cover(ask.map(done.contains) ?? false) }
            guard echo != nil else { return }
            if !done.isEmpty { self?.cheers += 1 }
            self?.tell(done.isEmpty ? say("이미 답한 것이에요") : say("\(done.count)개를 이번만 허용했어요"))
        }
    }

    // MARK: 결과 아래의 한 줄

    /// 결과 카드의 한 줄에 달린 단추(되돌리기, 둘 다 살려 합치기 …).
    @discardableResult
    public func press(_ act: Need.Act, job: Int, thread: Int?) -> Need.Act.Move? {
        guard case .call(let call) = act.move else { return act.move }
        self.act(call, saying: say("\(act.label) · 알렸어요"), refresh: refresh(job: job, thread: thread)) { [weak self] in if $0 != nil { self?.refresh(job: job, thread: thread)() } }
        return nil
    }

    // MARK: 안쪽

    /// 카드는 누르자마자 사라진다. 본체가 따로 말하지 않아도 무엇을 눌렀는지는 한마디 남긴다.
    private static func said(_ act: Need.Act, on need: Need) -> String {
        switch (need.kind, act.id) {
        case (.message, _): act.label
        case (.signal, "go"): say("맡겼어요")
        case (.signal, "skip"): say("넘겼어요")
        case (.signal, "trust"): say("이곳은 앞으로 늘 맡길게요")
        case (.memo, "later"): say("나중에 다시 물어요")
        default: say("\(act.label) · 알렸어요")
        }
    }

    private func answer(_ call: Call, _ turn: Turn, _ words: String, _ isGood: Bool) {
        let gone = remove(turn, then: .working)
        act(call, saying: words, refresh: refresh(turn)) { [weak self] echo in
            gone(echo != nil)
            if echo != nil, isGood { self?.cheers += 1 }
        }
    }

    /// 밖으로 보내는 것은 몇 초 뒤에 한다. 기다리지 않는 본체라면 보통 답처럼 카드를 거둔다.
    private func hold(_ call: Call, _ delay: Int, _ turn: Turn, _ words: String, _ isGood: Bool) {
        let guess = set(hold: Need.Hold(delay, undo: turn.need.ask.map(API.takeBack)), on: turn)
        act(call, refresh: refresh(turn)) { [weak self] echo in
            guess(false)
            guard let self, let echo else { return }
            if isGood { cheers += 1 }
            if echo.hold == nil, echo.line == nil { tell(words) }
            (echo.hold.map { self.set(hold: $0, on: turn) } ?? remove(turn, then: .working))(true)
        }
    }

    private func set(hold: Need.Hold?, on turn: Turn) -> Cover {
        let id = turn.id
        let covers = [
            guess { $0.set(hold: hold, on: id) },
            turn.thread.map { threads.cover($0) { if $0.need?.ref == id { $0.need?.hold = hold } } },
        ]
        return { keeps in covers.forEach { $0?(keeps) } }
    }

    /// 카드를 거두고 그 스레드를 다음 모습으로. 스레드에 다른 물음이 있으면 그것이 이어서 보인다.
    private func remove(_ turn: Turn, then mark: Mark) -> Cover {
        let id = turn.id
        var covers = [guess { $0.remove(turn: id) }]
        if let thread = turn.thread {
            covers.append(
                threads.cover(thread) { chat in
                    // 그 사이 다른 것을 물어 왔으면 그 물음은 둔다
                    guard chat.need?.ref == id else { return }
                    chat.need = nil
                    chat.mark = mark
                })
            covers.append(
                threads.bench.cover { rows in
                    guard let i = rows.firstIndex(where: { $0.id == thread }), rows[i].phase == .mine else { return }
                    if let need = rows[i].need, need.ref != id { return }
                    rows[i].need = nil
                    rows[i].phase = mark == .working ? .working : .done
                })
        }
        return { keeps in covers.forEach { $0(keeps) } }
    }

    private func refresh(_ turn: Turn) -> () -> Void { refresh(job: turn.need.job, thread: turn.thread) }

    /// 그 일과 스레드를 보고 있는 화면이 새것을 가져온다.
    private func refresh(job: Int?, thread: Int?) -> () -> Void {
        { [weak self] in
            guard let self else { return }
            if let thread { threads.refresh(thread) }
            if let job { work.refresh(job: job) }
        }
    }

    /// 거둘 수 있는 몇 초가 지나면 카드를 치운다. 본체의 소식을 기다리지 않는다.
    func watchHolds() {
        sweep?.cancel()
        guard let end = work.turns.compactMap(\.need.hold?.ends).min() else { return sweep = nil }
        sweep = Task { [weak self] in
            try? await Task.sleep(for: .seconds(max(0, end.timeIntervalSinceNow) + 0.05))
            if !Task.isCancelled { self?.draw() }
        }
    }
}

/// 답한 뒤 본체가 할 일을 화면에서 먼저 해 두는 것.
nonisolated extension World {
    mutating func remove(turn id: String) {
        if let ask = asks.first(where: { $0.need.ref == id }) { close(ask: ask.id) }
        if let i = pending.firstIndex(where: { $0.need?.ref == id }) {
            let thread = pending[i].id
            if let next = asks.first(where: { $0.thread == thread }) { pending[i].need = next.need } else { pending.remove(at: i) }
        }
        let ref = JSON.string(id).tail
        if let ref, id.hasPrefix("mine:") { finish(todo: ref) }
        if let ref, id.hasPrefix("msg:") { answered(ref) }
    }

    mutating func set(hold: Need.Hold?, on id: String) {
        for i in pending.indices where pending[i].need?.ref == id { pending[i].need?.hold = hold }
        for i in asks.indices where asks[i].need.ref == id {
            var need = asks[i].need
            need.hold = hold
            asks[i].card = need
        }
    }
}
