#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 모든 대화와 초안: 왼쪽에 찾고 거르는 목록, 넓으면 오른쪽에 고른 줄의 미리보기와 프로젝트별 보기.
struct BenchDesk: View {
    @Environment(Plop.self) private var plop
    @State private var hand = Hand()
    /// 미리 보는 줄. 아직 고르지 않았으면 맨 위의 것이다.
    @State private var pick: Int?
    @State private var width: CGFloat = 0

    var body: some View {
        let board = plop.threads.board
        let rows = board.piles.filter { !board.isFolded($0) }.flatMap(\.rows)
        let now = rows.first { $0.id == pick } ?? rows.first
        let isWide = width >= 720
        HStack(spacing: 0) {
            BenchColumn(board: board, hand: hand, lit: isWide ? now?.id : nil)
                .frame(width: isWide ? min(min(410, max(340, width * 0.31)), max(300, width - 420)) : nil)
            if isWide {
                Tone.line.frame(width: 1)
                BenchPeek(rows: rows, now: now, board: board, pick: $pick)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        .task {
            // 줄을 길게 누른 메뉴에 프로젝트의 이름들과 지금 권한이 나온다
            plop.projects.cards.know()
            plop.settings.permission.know()
        }
        .task(id: plop.work.peers.isEmpty) { if !plop.work.peers.isEmpty { await plop.work.afar.watch() } }
    }
}

/// 왼쪽 목록: 이름, 찾는 칸, 거르개, 줄들.
private struct BenchColumn: View {
    @Bindable var board: Board
    let hand: Hand
    let lit: Int?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @FocusState private var isTyping: Bool
    @State private var isBusy = false
    @State private var place = ScrollPosition(edge: .top)

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            head
            field
            if let room = board.room { BenchScope(room: room) { board.room = nil } }
            BenchFilters(board: board)
            Tone.line.frame(height: 1)
            Loaded(plop.threads.bench) { _ in list } wait: { PlopDesign.Mark.running.frame(maxWidth: .infinity).padding() }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .bottomBar { if let picked = hand.picked { PickBar(picked: picked, hand: hand) } }
        .background {
            Button(say("스레드 찾기")) { isTyping = true }.keyboardShortcut("f", modifiers: [.option, .command]).opacity(0).accessibilityHidden(true)
        }
    }

    private var head: some View {
        HStack(spacing: 2) {
            Text(say("작업실")).tracking(-0.35).type(18, .bold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            Spacer(minLength: Space.small)
            if hand.picked == nil {
                DeskMenu(.filter, say("보기"), side: 32) { BenchLook(board: board, hand: hand, go: go).groups }.fixedSize()
                DeskButton(.retry, say("작업실 새로고침"), side: 32) { reload() }.disabled(isBusy)
            } else {
                DeskButton(.check, say("마치기"), side: 32) { hand.picked = nil }
            }
        }
        .padding(.horizontal, 16)
        .frame(height: 54)
    }

    private var field: some View {
        let words = board.room.map { say("\($0) 안에서 검색") } ?? say("대화, 프로젝트, 모델 검색")
        return HStack(spacing: 8) {
            Glyph(.search, 13).foregroundStyle(Tone.muted)
            TextField(words, text: $board.word, prompt: Text(words).foregroundStyle(Tone.hint))
                .textFieldStyle(.plain)
                .focused($isTyping)
                .onSubmit { if let first = board.piles.first?.rows.first { go(.thread(first.id)) } }
            if !board.word.isEmpty || board.room != nil {
                Button { (board.word, board.room) = ("", nil) } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(Tone.muted).frame(width: 32, height: 32).contentShape(Rectangle()) }
                    .buttonStyle(DimStyle())
                    .accessibilityLabel(say("검색 지우기"))
            }
        }
        .type(13)
        .padding(.leading, 12)
        .padding(.trailing, 4)
        .frame(minHeight: 34)
        .background(Tone.well, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
        .padding(.horizontal, 16)
        .padding(.bottom, 4)
    }

    private var list: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if board.piles.isEmpty, far.isEmpty { none }
                ForEach(board.piles) { pile in
                    if !pile.name.isEmpty { PileHead(pile: pile, board: board).padding(.horizontal, 7) }
                    if !board.isFolded(pile) {
                        ForEach(pile.rows) { row in
                            BenchLine(row: row, isTwin: board.twins.contains(row.id), isLit: lit == row.id, hand: hand)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 3)
                            Tone.line.frame(height: 1).padding(.horizontal, 16)
                        }
                    }
                }
                if !far.isEmpty { FarRows(rows: far).padding(.horizontal, 7) }
            }
            .padding(.top, 6)
            .padding(.bottom, 18)
        }
        .scrollPosition($place)
        // 다른 것을 찾으면 맨 위부터
        .onChange(of: [board.word, board.room ?? "", board.filter.rawValue]) { place.scrollTo(edge: .top) }
    }

    private var none: some View {
        VStack(spacing: 0) {
            Text(say("스레드 없음")).foregroundStyle(Tone.muted).padding(.top, 32)
            if !board.isWhole { DeskPill(say("전체 보기")) { board.showAll() }.padding() }
        }
        .type(13)
        .frame(maxWidth: .infinity)
    }

    /// 다른 컴퓨터의 것 가운데 지금 거르는 것에 드는 줄.
    private var far: [Peer.Row] {
        guard !plop.work.peers.isEmpty, board.word.isEmpty, board.room == nil, hand.picked == nil else { return [] }
        return (plop.work.afar.value ?? []).filter { board.filter.takes($0.phase) }
    }

    private func reload() {
        isBusy = true
        Task {
            await plop.threads.bench.reload()
            isBusy = false
        }
    }
}

/// 한 프로젝트만 보는 중이라는 알약. 누르면 풀린다.
private struct BenchScope: View {
    let room: String
    let drop: () -> Void

    var body: some View {
        Button(action: drop) {
            HStack(spacing: 6) {
                ProjectMark(room, 12).foregroundStyle(Tone.muted)
                Text(room).type(13, .semibold).lineLimit(1)
                Glyph(.close, 10, .semibold).foregroundStyle(Tone.muted)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(Tone.well, in: Capsule())
            .frame(minHeight: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .help(say("프로젝트 필터 해제"))
        .accessibilityLabel(say("\(room) 필터 해제"))
        .padding(.horizontal, 16)
    }
}

/// 거르개. 자리가 좁으면 뒤의 것부터 "더 보기" 안으로 들어간다.
private struct BenchFilters: View {
    @Bindable var board: Board

    var body: some View {
        ViewThatFits(in: .horizontal) {
            if count(.fresh) > 0 { bar([.all, .mine, .working, .fresh]) }
            bar([.all, .mine, .working])
            bar([.all, .mine])
            bar([.all])
        }
        .padding(.horizontal, 16)
    }

    private func count(_ filter: Bench.Filter) -> Int { board.tally[filter] ?? 0 }

    private func bar(_ shown: [Bench.Filter]) -> some View {
        let rest = Bench.Filter.allCases.filter { !shown.contains($0) }
        let isRest = rest.contains(board.filter)
        return HStack(spacing: 15) {
            ForEach(shown, id: \.self) { filter in
                Button { board.filter = filter } label: {
                    HStack(spacing: 4) {
                        Text(filter.name)
                        if count(filter) > 0 { Text(verbatim: "\(count(filter))").monospacedDigit().opacity(0.8) }
                    }
                    .modifier(BenchFace(isOn: board.filter == filter))
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(board.filter == filter ? .isSelected : [])
            }
            Menu {
                ForEach(rest, id: \.self) { filter in
                    Toggle(isOn: Binding { board.filter == filter } set: { _ in board.filter = filter }) { Text(verbatim: "\(filter.name)  \(count(filter))") }
                }
            } label: {
                HStack(spacing: 4) {
                    Text(isRest ? board.filter.name : say("더 보기"))
                    Glyph(.down, 10, .medium)
                }
                .modifier(BenchFace(isOn: isRest))
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .accessibilityHint(say("작업실 필터 선택"))
        }
        .fixedSize()
    }
}

/// 거르개 하나의 얼굴: 고른 것은 진하고 아래에 선이 있다.
private struct BenchFace: ViewModifier {
    let isOn: Bool

    func body(content: Content) -> some View {
        content
            .type(12.5, isOn ? .semibold : .medium)
            .foregroundStyle(isOn ? Tone.strong : Tone.muted)
            .frame(minWidth: 32, minHeight: 38)
            .contentShape(Rectangle())
            .overlay(alignment: .bottom) { Capsule().fill(isOn ? Tone.strong : .clear).frame(height: 2) }
    }
}

/// 목록의 한 줄: 이름, 요약, 프로젝트와 모델. 오른쪽에 상태와 고정.
private struct BenchLine: View {
    let row: Bench
    let isTwin: Bool
    let isLit: Bool
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.apart) private var apart

    var body: some View {
        if hand.deed(on: row.id) == .rename {
            RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }
        } else {
            let menu = ThreadMenu(row: row, plop: plop, hand: hand, apart: apart)
            HStack(spacing: 0) {
                if let picked = hand.picked { PickMark(on: picked.contains(row.id)).padding(.leading, 6) }
                Button(action: press) { face }
                    .buttonStyle(.plain)
                    .accessibilityValue([row.phase == .done ? nil : row.phase.name, row.isPinned ? say("고정됨") : nil].compactMap(\.self).joined(separator: ", "))
                if isTwin { Text(verbatim: "#\(row.id)").type(12).monospacedDigit().foregroundStyle(Tone.faint).lineLimit(1).frame(width: 54, alignment: .trailing).padding(.trailing, 6) }
                pin
            }
            .background { RoundedRectangle(cornerRadius: 10, style: .continuous).fill(isChosen ? Tone.chosen : isLit ? Tone.hover : .clear) }
            .heldMenu { menu.groups }
            .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
            .draggable(Place.thread(row.id).url ?? URL(filePath: "/"))
        }
    }

    private var isChosen: Bool { hand.picked?.contains(row.id) == true }

    private var face: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 6) {
                Text(row.title).type(14, .semibold).foregroundStyle(Tone.strong).lineLimit(2)
                if !row.draft.isEmpty { DraftSign() }
            }
            if let line = row.line { Text(line).type(13).foregroundStyle(Tone.muted).lineLimit(1) }
            let words = [row.project, row.maker].compactMap(\.self).joined(separator: " · ")
            if !words.isEmpty { Text(words).type(12.5).foregroundStyle(Tone.faint).lineLimit(1) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.leading, 9)
        .padding(.trailing, row.phase == .done ? 4 : 28)
        .padding(.vertical, 9)
        .contentShape(Rectangle())
        .overlay(alignment: .trailing) { row.phase.treeMark.frame(width: 20, height: 20).accessibilityHidden(true) }
    }

    private var pin: some View {
        let words = row.isPinned ? say("고정 해제") : say("고정")
        return Button { plop.pin(thread: row.id, !row.isPinned) } label: {
            Glyph(.pin, 13, filled: row.isPinned).foregroundStyle(row.isPinned ? Tone.strong : Tone.faint).frame(width: 30, height: 30).contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .help(words)
        .accessibilityLabel(words)
    }

    private func press() { if hand.picked == nil { go(.thread(row.id)) } else { hand.toggle(row.id) } }
}
#endif
