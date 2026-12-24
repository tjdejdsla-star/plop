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

    #if os(macOS)
    public var body: some View { BenchDesk() }
    #else
    public var body: some View {
        let board = plop.threads.board
        Leaf(hand.picked.map { say("\($0.count)개 고름") } ?? say("작업실"), .plain) {
            Loaded(plop.threads.bench) { _ in BenchList(board: board, hand: hand) } wait: { LinesWait() }
        } tail: {
            if hand.picked == nil {
                let look = BenchLook(board: board, hand: hand, go: go)
                BarMenu(.dots, say("골라 보기")) { look.phone }
            } else {
                BarButton(.check, say("마치기")) { hand.picked = nil }
            }
        }
    }
    #endif
}

#if os(iOS)
/// 거르는 단추와 줄들.
private struct BenchList: View {
    let board: Board
    let hand: Hand
    @Environment(Plop.self) private var plop
    @State private var place = ScrollPosition(edge: .top)

    var body: some View {
        let far = self.far
        Lines {
            BenchTabs(board: board).padding(.bottom, hasHeads ? 0 : 10)
            ForEach(board.piles) { pile in
                if hasHeads, !pile.name.isEmpty { PileHead(pile: pile, board: board) }
                if !hasHeads || !board.isFolded(pile) {
                    ForEach(pile.rows) { ThreadRow($0, hand, names: board.group != .project, isTwin: board.twins.contains($0.id)) }
                }
            }
            if board.piles.isEmpty, far.isEmpty { none }
            if !far.isEmpty { FarRows(rows: far) }
        }
        .scrollPosition($place)
        // 다른 것을 찾으면 맨 위부터
        .onChange(of: [board.word, board.filter.rawValue]) { place.scrollTo(edge: .top) }
        // 줄이 하나도 없을 때도 붙어 있어야 새로 생긴 줄이 온다
        .task(id: plop.work.peers.isEmpty) { if !plop.work.peers.isEmpty { await plop.work.afar.watch() } }
        .task {
            // 줄을 길게 누른 메뉴에 프로젝트의 이름들과 지금 권한이 나온다
            plop.projects.cards.know()
            plop.settings.permission.know()
        }
        .bottomBar { bar }
        .refreshable { await plop.threads.bench.reload() }
    }

    /// 상태 하나만 골라 보면 머리가 위 칸의 이름을 되풀이할 뿐이다.
    private var hasHeads: Bool { board.filter == .all || board.group != .phase }

    @ViewBuilder private var bar: some View {
        if let picked = hand.picked {
            PickBar(picked: picked, hand: hand)
        } else {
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
        if board.word.isEmpty {
            switch board.filter {
            case .mine: Blank(say("확인할 일 없음"), .check)
            case .working: Blank(say("진행 중인 일 없음"), .plop)
            case .all: Blank(say("스레드 없음"), .plop)
            default: Blank(say("스레드 없음"), .tray)
            }
        } else {
            Blank(say("“\(board.word)” 검색 결과 없음"), .search)
        }
    }
}
#endif

/// 붙여 둔 다른 컴퓨터에서 하는 중이거나 나를 기다리는 것. 답은 그 컴퓨터의 plop 에서 한다.
struct FarRows: View {
    let rows: [Peer.Row]

    var body: some View {
        #if os(macOS)
        SectionHead(say("다른 컴퓨터"), count: rows.count).padding(.horizontal, Space.medium).frame(minHeight: Extent.touch).padding(.top, Space.small)
        #else
        PileName(name: say("다른 컴퓨터"), count: rows.count).padding(.leading, Space.medium).frame(minHeight: Extent.touch)
        #endif
        ForEach(rows) { row in
            let sign = row.phase.treeMark.accessibilityLabel(row.phase.name)
            Row(row.title, sub: row.line, note: row.mac) {
                if Taste.isMac { sign } else { ThreadRow.margin }
            } tail: {
                if !Taste.isMac { sign }
            }
            .accessibilityElement(children: .combine)
        }
    }
}

#if os(iOS)
/// 위 칸. 늘 있는 셋과, "…"에서 다른 것을 골랐으면 그것까지.
private struct BenchTabs: View {
    @Bindable var board: Board

    static let main: [Bench.Filter] = [.all, .mine, .working]

    var body: some View {
        let shown = Self.main + (Self.main.contains(board.filter) ? [] : [board.filter])
        Chooser($board.filter, shown.map { filter in Choice(filter, filter.name, count: filter == .all ? 0 : board.tally[filter] ?? 0) })
            .padding(.horizontal, Space.medium)
            .padding(.top, 16)
            .padding(.bottom, 4)
    }
}
#endif

/// 무엇끼리 묶고 어느 차례로 볼지, 그리고 목록 전체에 하는 것.
struct BenchLook {
    let board: Board
    let hand: Hand
    let go: Go

    #if os(macOS)
    var groups: [[MenuItem]] { [piles, orders, whole] }
    #else
    /// 위 칸에 없는 거르개. 해당하는 줄이 있는 것만 보인다.
    var others: [Bench.Filter] {
        Bench.Filter.allCases.filter { !BenchTabs.main.contains($0) && (board.filter == $0 || board.tally[$0] ?? 0 > 0) }
    }

    var phone: [[MenuItem]] {
        [
            [MenuItem(Bench.Filter.all.name, chosen: BenchTabs.main.contains(board.filter)) { board.filter = .all }]
                + others.map { filter in
                    MenuItem("\(filter.name)  \(board.tally[filter] ?? 0)", chosen: board.filter == filter) { board.filter = filter }
                },
            [MenuItem(say("묶기"), under: [piles]), MenuItem(say("차례"), under: [orders])],
            whole + [MenuItem(say("새 스레드"), .write) { go(.newThread()) }],
        ]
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
