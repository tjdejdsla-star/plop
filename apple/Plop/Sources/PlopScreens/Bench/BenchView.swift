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
                if rows.isEmpty, Taste.isMac { first } else { BenchList(board: board, hand: hand) }
            } wait: {
                LinesWait()
            }
        } tail: {
            if hand.picked == nil {
                #if os(macOS)
                BarMenu(.filter, say("보기")) { BenchLook(board: board, hand: hand, go: go).groups }
                BarButton(.write, say("새 스레드"), keys: "⌘N") { go(.newThread()) }
                #else
                let look = BenchLook(board: board, hand: hand, go: go)
                if Novel.menus.isIn || !look.others.isEmpty { BarMenu(.dots, say("골라 보기")) { look.phone } }
                #endif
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
            #if os(macOS)
            BenchHead(board: board, typing: $typing)
            #else
            BenchTabs(board: board).padding(.bottom, hasHeads ? 0 : 10)
            #endif
            ForEach(board.piles) { pile in
                if hasHeads, !pile.name.isEmpty { PileHead(pile: pile, board: board) }
                if !hasHeads || !board.isFolded(pile) {
                    ForEach(pile.rows) { ThreadRow($0, hand, names: board.group != .project, isTwin: board.twins.contains($0.id)) }
                }
            }
            if board.piles.isEmpty, far.isEmpty { none }
            if !far.isEmpty { FarRows(rows: far) }
        }
        // 줄이 하나도 없을 때도 붙어 있어야 새로 생긴 줄이 온다
        .task(id: plop.work.peers.isEmpty) { if !plop.work.peers.isEmpty { await plop.work.afar.watch() } }
        .task {
            // 줄을 길게 누른 메뉴에 프로젝트의 이름들과 지금 권한이 나온다
            plop.projects.cards.know()
            plop.settings.permission.know()
        }
        .bottomBar { bar }
        .refreshable { await plop.threads.bench.reload() }
        #if os(macOS)
        .background {
            Button(say("스레드 찾기")) { typing = true }.keyboardShortcut("f", modifiers: [.option, .command]).opacity(0).accessibilityHidden(true)
        }
        #endif
    }

    /// 상태 하나만 골라 보면 머리가 위 칸의 이름을 되풀이할 뿐이다(아이폰).
    private var hasHeads: Bool { Taste.isMac || board.filter == .all || board.group != .phase }

    @ViewBuilder private var bar: some View {
        if let picked = hand.picked {
            PickBar(picked: picked, hand: hand)
        } else if !Taste.isMac {
            @Bindable var board = board
            FindBar($board.word, say("스레드 찾기"))
        }
    }

    /// 다른 컴퓨터의 것 가운데 지금 거르는 것에 드는 줄.
    private var far: [Peer.Row] {
        guard !plop.work.peers.isEmpty, board.word.isEmpty, hand.picked == nil else { return [] }
        return (plop.work.afar.value ?? []).filter { board.filter.takes($0.phase) }
    }

    @ViewBuilder private var none: some View {
        #if os(macOS)
        Blank(board.word.isEmpty ? say("여기에는 지금 없어요") : say("“\(board.word)”에 맞는 스레드가 없어요"), .search) {
            GlassButton(say("모두 보기")) { board.showAll() }
        }
        #else
        if board.word.isEmpty {
            switch board.filter {
            case .mine: Blank(say("확인할 일 없음"), .check)
            case .working: Blank(say("진행 중인 일 없음"), .plop)
            default: Blank(say("스레드 없음"), .plop)
            }
        } else {
            Blank(say("“\(board.word)” 검색 결과 없음"), .search)
        }
        #endif
    }
}

/// 붙여 둔 다른 컴퓨터에서 하는 중이거나 나를 기다리는 것. 답은 그 컴퓨터의 plop 에서 한다.
private struct FarRows: View {
    let rows: [Peer.Row]

    var body: some View {
        #if os(macOS)
        SectionHead(say("다른 컴퓨터"), count: rows.count).padding(.horizontal, Space.medium).frame(minHeight: Extent.touch).padding(.top, Space.small)
        #else
        PileName(name: say("다른 컴퓨터"), count: rows.count).padding(.leading, Space.medium).frame(minHeight: Extent.touch)
        #endif
        ForEach(rows) { row in
            let sign = row.phase.mark.sign.accessibilityLabel(row.phase.name)
            Row(row.title, sub: row.line, note: row.mac) {
                if Taste.isMac { sign } else { ThreadRow.margin }
            } tail: {
                if !Taste.isMac { sign }
            }
            .accessibilityElement(children: .combine)
        }
    }
}

#if os(macOS)
/// 찾는 칸과 거르는 단추.
private struct BenchHead: View {
    @Bindable var board: Board
    @Binding var typing: Bool

    private static let filters: [Bench.Filter] = [.all, .mine, .working, .fresh, .later]

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Field($board.word, say("스레드 찾기"), .search, focus: $typing)
            Chooser($board.filter, Self.filters.map { filter in
                Choice(filter, filter.name, count: filter == .all ? 0 : board.counts[filter] ?? 0)
            })
        }
        .padding(.horizontal, Space.tight)
        .padding(.bottom, Space.small)
    }
}
#else
/// 위 칸. 늘 있는 셋과, "…"에서 다른 것을 골랐으면 그것까지.
private struct BenchTabs: View {
    @Bindable var board: Board

    static let main: [Bench.Filter] = [.all, .mine, .working]

    var body: some View {
        let shown = Self.main + (Self.main.contains(board.filter) ? [] : [board.filter])
        Chooser($board.filter, shown.map { filter in Choice(filter, filter.name, count: filter == .all ? 0 : board.counts[filter] ?? 0) })
            .padding(.horizontal, Space.medium)
            .padding(.top, 16)
            .padding(.bottom, 4)
    }
}
#endif

/// 무엇끼리 묶고 어느 차례로 볼지, 그리고 목록 전체에 하는 것.
private struct BenchLook {
    let board: Board
    let hand: Hand
    let go: Go

    #if os(macOS)
    var groups: [[MenuItem]] { [piles, orders, whole] }
    #else
    /// 위 칸에 없는 거르개. 해당하는 줄이 있는 것만 보인다.
    var others: [Bench.Filter] {
        Bench.Filter.allCases.filter { !BenchTabs.main.contains($0) && (board.filter == $0 || board.counts[$0] ?? 0 > 0) }
    }

    var phone: [[MenuItem]] {
        [
            [MenuItem(Bench.Filter.all.name, chosen: BenchTabs.main.contains(board.filter)) { board.filter = .all }]
                + others.map { filter in
                    MenuItem("\(filter.name)  \(board.counts[filter] ?? 0)", chosen: board.filter == filter) { board.filter = filter }
                },
        ] + (Novel.menus.isIn ? [
            [MenuItem(say("묶기"), under: [piles]), MenuItem(say("차례"), under: [orders])],
            whole + [MenuItem(say("새 스레드"), .write) { go(.newThread()) }],
        ] : [])
    }
    #endif

    private var piles: [MenuItem] {
        Bench.Group.allCases.map { group in MenuItem(group.name, chosen: board.group == group) { board.group = group } }
    }

    private var orders: [MenuItem] {
        Bench.Order.allCases.map { order in MenuItem(order.name, chosen: board.order == order) { board.order = order } }
    }

    private var whole: [MenuItem] {
        [
            MenuItem(say("여러 개 고르기"), .check) { hand.picked = [] },
            MenuItem(say("보관한 스레드"), .archive) { go(.archive) },
        ]
    }
}
