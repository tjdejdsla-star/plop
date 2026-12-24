import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업실: 스레드 모두를 한 목록으로. Mac 에서는 같은 것이 창의 왼쪽 목록 칸이 된다.
/// 고른 줄은 `.environment(\.here, place)` 로 받는다.
public struct BenchView: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.dynamicTypeSize) private var textSize
    @State private var hand = Hand()

    public init() {}

    #if os(macOS)
    public var body: some View { BenchDesk().environment(\.go, seen) }
    #else
    public var body: some View {
        let board = plop.threads.board
        Leaf(hand.picked.map { say("\($0.count)개 고름") } ?? say("작업실"), .plain) {
            Loaded(plop.threads.bench, asLine: Space.medium) { _ in BenchList(board: board, hand: hand) } wait: { LinesWait() }
        } tail: {
            if hand.picked == nil {
                let look = BenchLook(board: board, hand: hand, go: go)
                BarMenu(.dots, say("골라 보기")) { look.phone(filters: !textSize.isAccessibilitySize) }
            } else {
                BarButton(.check, say("마치기")) { hand.picked = nil }
            }
        }
        .environment(\.go, seen)
    }
    #endif

    /// 연 대화에서 돌아오면 미리보기가 그 대화에 가 있다.
    private var seen: Go {
        Go { [board = plop.threads.board, go] place in
            if let id = place.thread { board.peek = id }
            go(place)
        }
    }
}

#if os(iOS)
/// 거르는 단추와 줄들.
private struct BenchList: View {
    let board: Board
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.isElsewhere) private var isElsewhere
    @Environment(\.dynamicTypeSize) private var textSize
    @State private var place = ScrollPosition(edge: .top)
    @State private var isTyping = false

    var body: some View {
        let far = self.far
        Lines {
            if let room = board.room { BenchScope(room: room) { board.room = nil } }
            Group { if isReading { ReadingTabs(board: board) } else { BenchTabs(board: board) } }.padding(.bottom, hasHeads ? 0 : 10)
            if isReading { large } else { usual }
            if board.piles.isEmpty, far.isEmpty { none }
            if !far.isEmpty { FarRows(rows: far) }
        }
        .scrollPosition($place)
        // 다른 것을 찾으면 맨 위부터
        .onChange(of: [board.word, board.room ?? "", board.filter.rawValue]) { place.scrollTo(edge: .top) }
        // 다른 탭으로 가면 찾던 말을 거둔다
        .onChange(of: isElsewhere) { if isElsewhere { board.word = "" } }
        // 줄이 하나도 없을 때도 붙어 있어야 새로 생긴 줄이 온다
        .task(id: plop.work.peers.isEmpty) { if !plop.work.peers.isEmpty { await plop.work.afar.watch() } }
        .task {
            // 줄을 길게 누른 메뉴에 프로젝트의 이름들과 지금 권한이 나온다
            plop.projects.cards.know()
            plop.settings.permission.know()
        }
        .bottomBar { bar }
        .background { if width == .regular { BenchKeys(board: board, isTyping: $isTyping) } }
        .refreshable { await plop.threads.bench.reload() }
    }

    private var usual: some View {
        ForEach(board.piles) { pile in
            if hasHeads, !pile.name.isEmpty { PileHead(pile: pile, board: board) }
            if !hasHeads || !board.isFolded(pile) {
                ForEach(pile.rows) { ThreadRow($0, hand, names: board.group != .project, isTwin: board.twins.contains($0.id)) }
                    .environment(\.here, here ?? peek)
            }
        }
    }

    private var large: some View {
        ForEach(board.piles) { pile in
            if hasHeads, !pile.name.isEmpty { ReadingHead(name: pile.title) }
            ForEach(pile.rows) { ReadingRow(row: $0, hand: hand, isTwin: board.twins.contains($0.id)) }
                .environment(\.here, here ?? peek)
        }
    }

    private var isReading: Bool { textSize.isAccessibilitySize }

    /// 상태 하나만 골라 보면 머리가 위 칸의 이름을 되풀이할 뿐이다.
    private var hasHeads: Bool { board.filter == .all || board.group != .phase }

    @ViewBuilder private var bar: some View {
        if let picked = hand.picked {
            PickBar(picked: picked, hand: hand)
        } else {
            @Bindable var board = board
            FindBar($board.word, say("스레드 찾기"), focus: $isTyping) { if width == .regular, let first = board.open.first { go(.thread(first.id)) } }
        }
    }

    /// 곁에서 미리 보는 줄. 아이폰에는 곁이 없다.
    private var peek: Place? { width == .regular && hand.picked == nil ? (board.peek ?? board.open.first?.id).map { .thread($0) } : nil }

    /// 다른 컴퓨터의 것 가운데 지금 거르는 것에 드는 줄.
    private var far: [Peer.Row] {
        guard !plop.work.peers.isEmpty, board.word.isEmpty, board.room == nil, hand.picked == nil else { return [] }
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

#if os(iOS)
/// 아이패드에 붙인 글쇠: 찾기는 ⌘F 와 ⌘/, 다음 대화는 ⌥↓, 바로 답하려면 ⌘⌥↓. 연 대화가 없을 때의 ⌥↓ 는 곁의 미리보기가 받는다.
private struct BenchKeys: View {
    let board: Board
    @Binding var isTyping: Bool
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View {
        Group {
            Button(say("스레드 찾기")) { isTyping = true }.keyboardShortcut("f")
            Button(say("스레드 찾기")) { isTyping = true }.keyboardShortcut("/")
            if isTyping { Button(say("닫기")) { (board.word, isTyping) = ("", false) }.keyboardShortcut(.cancelAction) }
            Button(say("이전 대화에 답장")) { step(-1, talks: true) }.keyboardShortcut(.upArrow, modifiers: [.command, .option])
            Button(say("다음 대화에 답장")) { step(1, talks: true) }.keyboardShortcut(.downArrow, modifiers: [.command, .option])
            if here?.thread != nil {
                Button(say("이전 대화")) { step(-1) }.keyboardShortcut(.upArrow, modifiers: .option)
                Button(say("다음 대화")) { step(1) }.keyboardShortcut(.downArrow, modifiers: .option)
            }
        }
        .opacity(0)
        .accessibilityHidden(true)
    }

    private func step(_ by: Int, talks: Bool = false) {
        let ids = board.open.map(\.id), now = (here?.thread ?? board.peek).flatMap(ids.firstIndex)
        let next = now.map { $0 + by } ?? (by > 0 ? 0 : ids.count - 1)
        guard ids.indices.contains(next) else { return }
        board.peek = ids[next]
        go(.thread(ids[next]))
        if talks { plop.pens[.thread(ids[next])].isTyping = true }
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

    /// 큰 글자에서는 거르개가 모두 위의 메뉴에 있어 filters 를 끈다.
    func phone(filters: Bool) -> [[MenuItem]] {
        [
            !filters ? [] : [MenuItem(Bench.Filter.all.name, chosen: BenchTabs.main.contains(board.filter)) { board.filter = .all }]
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
