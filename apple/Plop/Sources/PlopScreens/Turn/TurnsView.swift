import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 답을 기다리는 것과 새 결과.
public struct TurnsView: View {
    enum Part: Hashable { case turns, fresh, later }

    @Environment(Plop.self) private var plop
    @State private var part: Part?

    public init() {}

    public var body: some View {
        let inbox = plop.work.inbox.value
        let now = part ?? first(inbox)
        Leaf(say("내 차례"), width: Extent.reading) {
            VStack(spacing: 0) {
                Chooser(Binding { now } set: { part = $0 }, choices(inbox))
                    .padding(.horizontal, Space.side)
                    .padding(.vertical, Space.small)
                    .frame(maxWidth: Extent.reading + Space.side * 2, alignment: .leading)
                switch now {
                case .turns: TurnList(turns: plop.work.turns)
                case .fresh: FreshList()
                case .later: LaterList()
                }
            }
        } tail: {
            if now == .fresh, let results = inbox?.results, results.count > 1 { BarWord(say("모두 읽음")) { results.forEach(plop.seen) } }
            if now == .turns, batch.count > 1 { BarWord(say("모두 이번만")) { if Press.take() { plop.onceAll(batch) } } }
        }
        .task { await plop.work.inbox.watch() }
    }

    private var batch: [Turn] { plop.work.turns.filter { $0.need.isBatch && $0.need.ask != nil && $0.need.hold == nil } }

    private func choices(_ inbox: Inbox?) -> [Choice<Part>] {
        [
            Choice(.turns, say("내 차례"), count: plop.work.count),
            Choice(.fresh, say("새 결과"), count: inbox?.results.count ?? plop.work.fresh),
            Choice(.later, say("나중에"), count: inbox?.later.count ?? 0),
        ]
    }

    /// 답할 것이 없으면 새 결과부터 보인다. 고른 뒤에는 바꾸지 않는다.
    private func first(_ inbox: Inbox?) -> Part {
        plop.work.turns.isEmpty && !(inbox?.results.isEmpty ?? true) ? .fresh : .turns
    }
}

/// 카드들. 맨 앞의 것에 글쇠로 답하고, 화살표로 다음 카드로 옮긴다.
private struct TurnList: View {
    let turns: [Turn]
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    /// 화살표로 옮겨 간 카드. 없으면 맨 앞.
    @State private var spot: String?
    /// 지금 카드가 뜬 때. 막 뜬 것은 잘못 누를 수 있어 잠깐 받지 않는다.
    @State private var since = ContinuousClock.now

    var body: some View {
        if turns.isEmpty {
            if plop.work.macAsks.isEmpty || pick(true, false) {
                Blank(say("다 답했어요"), .check, sub: say("plop 이 물어보면 여기에 떠요")).frame(maxHeight: .infinity, alignment: .top)
            } else {
                Column(width: Extent.reading, gap: Space.medium) { MacAskCard() }
            }
        } else {
            ScrollViewReader { place in
                Column(width: Extent.reading, gap: Space.medium) {
                    MacAskCard()
                    ForEach(turns) { turn in
                        TurnCard(turn)
                            .environment(\.isFirstTurn, turn.id == current?.id)
                            .focusRing(spot == turn.id, .bubble)
                            .id(turn.id)
                    }
                }
                .animation(Move.small, value: turns.map(\.id))
                .turnKeys { key in press(key, place) }
            }
            .onChange(of: current?.id) { since = .now }
        }
    }

    /// 몇 초를 기다리는 카드는 이미 답한 것이라 건너뛴다.
    private var open: [Turn] { turns.filter { $0.need.hold == nil } }
    private var current: Turn? { open.first { $0.id == spot } ?? open.first }

    private func press(_ key: TurnKey, _ place: ScrollViewProxy) -> Bool {
        guard let turn = current else { return false }
        switch key {
        case .up, .down:
            guard let i = open.firstIndex(of: turn) else { return false }
            let next = open[min(max(spot == nil ? i : i + (key == .down ? 1 : -1), 0), open.count - 1)]
            spot = next.id
            withAnimation(Move.small) { place.scrollTo(next.id) }
            return true
        case .enter: return answer(turn.need.main, turn)
        case .number(let n):
            let shown = turn.need.acts.filter { !$0.isTucked }
            return answer(shown.indices.contains(n - 1) ? shown[n - 1] : nil, turn)
        }
    }

    private func answer(_ act: Need.Act?, _ turn: Turn) -> Bool {
        guard ContinuousClock.now - since > .milliseconds(600) else { return true }
        guard let act else {
            if turn.need.acts.isEmpty, let thread = turn.thread { go(turn.need.opensDrafts ? .result(turn.need.job ?? 0) : .thread(thread)) }
            return true
        }
        guard Press.take() else { return true }
        if case .write = plop.press(act, on: turn), let thread = turn.thread {
            plop.pens[.thread(thread)].isTyping = true
            go(.thread(thread))
        }
        return true
    }
}
