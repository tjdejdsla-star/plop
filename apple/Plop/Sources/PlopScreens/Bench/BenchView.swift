import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업실: 스레드 모두를 한 목록으로. Mac 에서는 같은 것이 창의 왼쪽 목록 칸이 된다.
/// 고른 줄은 `.environment(\.here, place)` 로 받는다.
public struct BenchView: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var hand = Hand()

    public init() {}

    public var body: some View {
        let board = plop.threads.board
        Leaf(hand.picked.map { say("\($0.count)개 고름") } ?? say("작업실")) {
            Loaded(plop.threads.bench) { rows in
                if rows.isEmpty { first } else { BenchList(board: board, hand: hand) }
            } wait: {
                LinesWait()
            }
        } tail: {
            if hand.picked == nil {
                BarMenu(.filter, say("보기")) { BenchLook(board: board, hand: hand, go: go).groups }
                BarButton(.write, say("새 스레드"), keys: "⌘N") { go(.newThread()) }
            } else {
                BarButton(.check, say("마치기")) { hand.picked = nil }
            }
        }
    }

    private var first: some View {
        Blank(say("아직 스레드가 없어요"), .work, sub: say("일을 맡기면 스레드가 하나씩 생겨요")) {
            GlassButton(say("새 스레드"), .write, .main) { go(.newThread()) }
        }
    }
}

/// 거르는 단추와 줄들.
private struct BenchList: View {
    let board: Board
    let hand: Hand
    @Environment(Plop.self) private var plop
    @State private var typing = false

    var body: some View {
        Lines {
            BenchHead(board: board, typing: $typing)
            ForEach(board.piles) { pile in
                if !pile.name.isEmpty { PileHead(pile: pile, board: board) }
                if !board.isFolded(pile) {
                    ForEach(pile.rows) { ThreadRow($0, hand, names: board.group != .project, dated: board.twins.contains($0.id)) }
                }
            }
            if board.piles.isEmpty { none }
        }
        .bottomBar { if let picked = hand.picked { PickBar(picked: picked, hand: hand) } }
        .refreshable { await plop.threads.bench.reload() }
        #if os(macOS)
        .background { BenchKeys(board: board) { typing = true } }
        #endif
    }

    private var none: some View {
        Blank(board.word.isEmpty ? say("여기에는 지금 없어요") : say("“\(board.word)”에 맞는 스레드가 없어요"), .search) {
            GlassButton(say("모두 보기")) { board.showAll() }
        }
    }
}

/// 찾는 칸과 거르는 단추.
private struct BenchHead: View {
    @Bindable var board: Board
    @Binding var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Field($board.word, say("스레드 찾기"), .search, focus: $typing)
            Chooser($board.filter, Bench.Filter.allCases.map { filter in
                Choice(filter, filter.name, count: filter == .all ? 0 : board.counts[filter] ?? 0)
            })
        }
        .padding(.horizontal, Space.tight)
        .padding(.bottom, Space.small)
    }
}

#if os(macOS)
/// 글쇠로 목록 다루기: ⌥↑ ⌥↓ 로 앞뒤 스레드, ⌥⌘F 로 찾는 칸.
private struct BenchKeys: View {
    let board: Board
    let find: () -> Void
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        Group {
            Button(say("앞 스레드")) { step(-1) }.keyboardShortcut(.upArrow, modifiers: .option)
            Button(say("다음 스레드")) { step(1) }.keyboardShortcut(.downArrow, modifiers: .option)
            Button(say("스레드 찾기"), action: find).keyboardShortcut("f", modifiers: [.option, .command])
        }
        .opacity(0)
        .accessibilityHidden(true)
    }

    private func step(_ by: Int) {
        if let id = board.step(from: here?.thread, by: by) { go(.thread(id)) }
    }
}
#endif

/// 무엇끼리 묶고 어느 차례로 볼지, 그리고 목록 전체에 하는 것.
private struct BenchLook {
    let board: Board
    let hand: Hand
    let go: Go

    var groups: [[MenuItem]] {
        [
            Bench.Group.allCases.map { group in MenuItem(group.name, chosen: board.group == group) { board.group = group } },
            Bench.Order.allCases.map { order in MenuItem(order.name, chosen: board.order == order) { board.order = order } },
            [
                MenuItem(say("여러 개 고르기"), .check) { hand.picked = [] },
                MenuItem(say("보관한 스레드"), .archive) { go(.archive) },
            ],
        ]
    }
}
