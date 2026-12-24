import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 답을 기다리는 카드들. 새 결과와 나중에 볼 것은 카드 아래의 줄에서 연다.
public struct TurnsView: View {
    enum Part: Hashable { case turns, fresh, later }

    @Environment(Plop.self) private var plop
    @State private var part = Part.turns

    public init() {}

    public var body: some View {
        let inbox = plop.work.inbox.value
        Leaf(say("내 차례"), .plain, width: Extent.reading) {
            switch part {
            case .turns: TurnList(turns: plop.work.turns) { others(inbox) }
            case .fresh: tabbed(inbox) { FreshList() }
            case .later: tabbed(inbox) { LaterList() }
            }
        } tail: {
            if part == .fresh, let results = inbox?.results, results.count > 1 { BarWord(say("모두 읽음")) { results.forEach(plop.seen) } }
            if part == .turns, batch.count > 1 { BarWord(say("모두 이번만")) { if Press.take() { plop.onceAll(batch) } } }
        }
        .task { await plop.work.inbox.watch() }
    }

    /// 카드 다음에 놓이는 줄. 그쪽에 볼 것이 있을 때만.
    @ViewBuilder private func others(_ inbox: Inbox?) -> some View {
        ForEach(choices(inbox).dropFirst()) { choice in
            if choice.many > 0, Novel.turns.isIn {
                Row(choice.name, note: "\(choice.many)", opens: true) { withAnimation(Move.small) { part = choice.part } }
            }
        }
    }

    private func tabbed<Inside: View>(_ inbox: Inbox?, @ViewBuilder inside: () -> Inside) -> some View {
        VStack(spacing: 0) {
            Chooser($part, choices(inbox).map { Choice($0.part, $0.name, count: $0.many) })
                .padding(.horizontal, Space.side)
                .padding(.vertical, Space.small)
                .frame(maxWidth: Extent.reading + Space.side * 2, alignment: .leading)
            inside()
        }
    }

    private struct Pile: Identifiable {
        let part: Part
        let name: String
        let many: Int
        var id: Part { part }
    }

    private var batch: [Turn] { plop.work.turns.filter { $0.need.isBatch && $0.need.ask != nil && $0.need.hold == nil } }

    private func choices(_ inbox: Inbox?) -> [Pile] {
        [
            Pile(part: .turns, name: say("내 차례"), many: plop.work.count),
            Pile(part: .fresh, name: say("새 결과"), many: inbox?.results.count ?? plop.work.fresh),
            Pile(part: .later, name: say("나중에"), many: inbox?.later.count ?? 0),
        ]
    }
}

/// 카드들. 맨 앞의 것에 글쇠로 답하고, 화살표로 다음 카드로 옮긴다.
private struct TurnList<Foot: View>: View {
    let turns: [Turn]
    @ViewBuilder let foot: Foot
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    /// 화살표로 옮겨 간 카드. 없으면 맨 앞.
    @State private var spot: String?
    /// 지금 카드가 뜬 때. 막 뜬 것은 잘못 누를 수 있어 잠깐 받지 않는다.
    @State private var since = ContinuousClock.now

    var body: some View {
        if turns.isEmpty {
            Column(width: Extent.reading, gap: Space.medium) {
                MacAskCard()
                // 첫 소식이 오기 전에는 없다고 말하지 않는다
                if plop.isTold, plop.work.macAsks.isEmpty || isMac { Blank(say("확인할 일 없음"), .check).padding(.top, 40) }
                VStack(spacing: 0) { foot }
            }
        } else {
            ScrollViewReader { place in
                Column(width: Extent.reading, gap: pick(Space.small, Space.medium)) {
                    MacAskCard()
                    ForEach(turns) { turn in
                        TurnCard(turn)
                            .environment(\.isFirstTurn, turn.id == current?.id)
                            .overlay { if spot == turn.id { RoundedRectangle(cornerRadius: pick(14, 22), style: .continuous).strokeBorder(Tone.faint, lineWidth: 1).allowsHitTesting(false) } }
                            .padding(.top, !isMac && turn.id == turns.first?.id ? -4 : 0)
                            .id(turn.id)
                    }
                    // 카드의 옆 여백이 화면보다 좁다
                    .padding(.horizontal, pick(0, -4))
                    VStack(spacing: 0) { foot }.padding(.top, Space.small)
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
            let shown = turn.need.keyed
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
