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
        Leaf(hand.picked.map { say("\($0.count)개 고름") } ?? say("작업실"), .plain) {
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
        let far = self.far
        Lines {
            BenchHead(board: board, typing: $typing)
            ForEach(board.piles) { pile in
                if !pile.name.isEmpty { PileHead(pile: pile, board: board) }
                if !board.isFolded(pile) {
                    ForEach(pile.rows) { ThreadRow($0, hand, names: board.group != .project, dated: board.twins.contains($0.id)) }
                }
            }
            if board.piles.isEmpty, far.isEmpty { none }
            if !far.isEmpty { FarRows(rows: far) }
        }
        // 줄이 하나도 없을 때도 붙어 있어야 새로 생긴 줄이 온다
        .task(id: plop.work.peers.isEmpty) { if !plop.work.peers.isEmpty { await plop.work.afar.watch() } }
        .bottomBar { if let picked = hand.picked { PickBar(picked: picked, hand: hand) } }
        .refreshable { await plop.threads.bench.reload() }
        #if os(macOS)
        .background {
            Button(say("스레드 찾기")) { typing = true }.keyboardShortcut("f", modifiers: [.option, .command]).opacity(0).accessibilityHidden(true)
        }
        #endif
    }

    /// 다른 컴퓨터의 것 가운데 지금 거르는 것에 드는 줄.
    private var far: [Peer.Row] {
        guard !plop.work.peers.isEmpty, board.word.isEmpty, hand.picked == nil else { return [] }
        return (plop.work.afar.value ?? []).filter { board.filter.takes($0.phase) }
    }

    private var none: some View {
        Blank(board.word.isEmpty ? say("여기에는 지금 없어요") : say("“\(board.word)”에 맞는 스레드가 없어요"), .search) {
            GlassButton(say("모두 보기")) { board.showAll() }
        }
    }
}

/// 붙여 둔 다른 컴퓨터에서 하는 중이거나 나를 기다리는 것. 답은 그 컴퓨터의 plop 에서 한다.
private struct FarRows: View {
    let rows: [Peer.Row]

    var body: some View {
        SectionHead(say("다른 컴퓨터"), count: rows.count).padding(.horizontal, Space.medium).frame(minHeight: Extent.touch).padding(.top, Space.small)
        ForEach(rows) { row in
            Row(row.title, sub: row.line, note: row.mac) { row.phase.mark.sign.accessibilityLabel(row.phase.name) } tail: { EmptyView() }
                .accessibilityElement(children: .combine)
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
