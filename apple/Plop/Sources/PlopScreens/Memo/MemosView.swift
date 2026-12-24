import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메모: 담아 둔 링크와 생각, plop 이 찾아 온 것, 적용한 것, 보관한 것.
public struct MemosView: View {
    enum Part: String, CaseIterable {
        case kept, found, applied, folded

        var name: String {
            switch self {
            case .kept: say("담아 둠")
            case .found: say("찾아 온 것")
            case .applied: say("적용함")
            case .folded: say("보관")
            }
        }

        func holds(_ memo: Memo) -> Bool {
            switch self {
            case .kept: [.reading, .kept, .out].contains(memo.state)
            case .found: false
            case .applied: memo.state == .applied
            case .folded: memo.state == .folded
            }
        }
    }

    @State private var part = Part.kept
    @State private var hand = Hand()
    @State private var word = ""
    /// 아이폰의 아래 자리는 찾는 칸이고, `+` 를 누르면 쓰는 칸이 된다.
    @State private var isWriting = false
    @Environment(Plop.self) private var plop
    @Environment(\.isElsewhere) private var isElsewhere
    @Environment(\.accessibilityReduceMotion) private var isCalm

    init(_ part: Part = .kept) {
        #if DEBUG
        let part = UserDefaults.standard.string(forKey: "part").flatMap(Part.init) ?? part
        #endif
        _part = State(initialValue: part)
    }

    public var body: some View {
        Leaf(hand.picked.map { say("\($0.count)개 고름") } ?? say("메모"), .plain) {
            parts
                .animation(isCalm ? nil : .easeOut(duration: 0.3), value: part)
                .bottomBar { bar }
        } tail: {
            if hand.picked != nil {
                BarButton(.check, say("마치기")) { hand.picked = nil }
            } else {
                BarButton(.plus, say("새 메모"), action: write)
            }
        }
        .task { await plop.memos.page.watch() }
        .task { await plop.memos.tips.watch() }
        // 줄의 메뉴가 프로젝트의 이름을 보인다
        .task { await plop.projects.cards.watch() }
        .onChange(of: part) { hand.picked = nil }
        // 다른 탭으로 가면 찾던 말과 쓰는 칸을 거둔다. 쓰던 글은 남는다
        .onChange(of: isElsewhere) { if isElsewhere { (word, isWriting) = ("", false) } }
    }

    private var pen: Pen { plop.pens[NewMemo.target] }

    private func write() {
        if part != .kept { part = .kept }
        isWriting = true
        pen.isTyping = true
    }

    private func stopWriting() {
        pen.isTyping = false
        isWriting = false
    }

    @ViewBuilder private var parts: some View {
        if isMac {
            ZStack { content.id(part).transition(.opacity) }.topBar { head }
        } else {
            // 칸을 고르는 자리도 목록과 함께 올라간다
            ScrollView {
                VStack(spacing: 0) {
                    head
                    content.id(part).transition(.opacity)
                }
                .padding(.bottom, 58)
            }
            .livelyScroll()
            .slideRoom()
            .lifts()
            .refreshable {
                await plop.memos.page.reload()
                await plop.memos.tips.reload()
            }
        }
    }

    @ViewBuilder private var content: some View {
        if part == .found { TipList(word: word) } else { MemoList(part: part, word: $word, hand: hand) }
    }

    @ViewBuilder private var bar: some View {
        if let picked = hand.picked {
            MemoPickBar(picked: picked, isFolded: part == .folded, hand: hand)
        } else if Taste.isMac {
            if part == .kept { NewMemo() }
        } else if isWriting {
            VStack(spacing: 0) {
                BarAside(say("새 메모")) { stopWriting() }
                NewMemo { stopWriting() }.padding(.top, 6)
            }
        } else {
            FindBar($word, say("메모 찾기"))
        }
    }

    private var head: some View {
        Chooser($part, Part.allCases.map { Choice($0, $0.name) })
            .frame(maxWidth: Extent.home, alignment: .leading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, pick(6, 0))
            .padding(.top, pick(0, 16))
            .padding(.bottom, pick(0, 4))
    }
}

/// 한 칸의 메모를 놓을 차례대로. 그리는 동안 거르지 않게 자료가 바뀔 때 만들어 둔다.
struct MemoPiles: Equatable {
    enum Line: Equatable, Identifiable {
        case one(Memo)
        /// 함께 볼 것들.
        case many(MemoPage.Group, [Memo])

        var id: String {
            switch self {
            case .one(let memo): "\(memo.id)"
            case .many(let group, _): group.id
            }
        }
    }

    /// plop 이 해 보자고 하는 것.
    var offers: [Memo] = []
    var lines: [Line] = []

    init() {}

    init(_ page: MemoPage, _ holds: (Memo) -> Bool, word: String) {
        let sift = Sift(word)
        let rows = page.items.filter { memo in
            holds(memo) && (sift?.finds(Sift.Hay(memo.title, memo.line, memo.said, memo.gist, memo.group, memo.project, memo.source, memo.tags.joined(separator: " "))) ?? true)
        }
        // 카드로 먼저 내미는 것은 하나뿐이다. 나머지는 채운 점을 단 줄로 둔다
        let first = rows.first { $0.state == .out }
        offers = first.map { [$0] } ?? []
        let listed = rows.filter { $0.id != first?.id }
        lines = listed.filter(\.isPinned).map(Line.one) + Self.bundled(listed.filter { !$0.isPinned }, page.groups)
    }

    /// 같은 묶음이 둘 이상이면 처음 나온 자리에 한 줄로.
    private static func bundled(_ rows: [Memo], _ groups: [MemoPage.Group]) -> [Line] {
        let kin = Dictionary(grouping: rows.filter { $0.group != nil }) { $0.group ?? "" }.filter { $0.value.count > 1 }
        var seen: Set<String> = []
        return rows.compactMap { memo in
            guard let name = memo.group, let all = kin[name] else { return .one(memo) }
            guard seen.insert(name).inserted else { return nil }
            return .many(groups.first { $0.id == name } ?? .init(id: name, title: memo.title, count: all.count), all)
        }
    }
}

/// 메모 화면의 한 칸. Mac 에서는 제 자리에서 구르고, 아이폰에서는 화면이 통째로 구르니 줄만 내놓는다.
struct MemoRoll<Inside: View>: View {
    @ViewBuilder let inside: Inside

    var body: some View {
        if isMac {
            Lines { inside }
        } else {
            LazyVStack(alignment: .leading, spacing: 0) { inside }.padding(.horizontal, Space.small)
        }
    }
}

private struct MemoList: View {
    let part: MemosView.Part
    @Binding var word: String
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.accessibilityReduceMotion) private var isCalm
    /// 아직 받지 않았으면 nil. 다 읽기 전에 없다고 하지 않는다.
    @State private var piles: MemoPiles?
    /// 화면이 뜬 뒤에 받았다. 그때만 줄들이 내려앉는다.
    @State private var isAwaited = false
    @State private var opened: Set<String> = []
    @State private var isClearing = false

    var body: some View {
        let shelf = plop.memos.page
        if !Taste.isMac, shelf.value == nil, shelf.fault != nil {
            MemoRoll { MissedLine { await shelf.reload() }.padding(.horizontal, Space.medium).padding(.top, Space.large) }
        } else {
            loaded(shelf)
        }
    }

    private func loaded(_ shelf: Shelf<MemoPage>) -> some View {
        Loaded(shelf) { page in
            list
                .onChange(of: page, initial: true) { sift(page) }
                .onChange(of: word) { sift(page) }
        } wait: {
            if Taste.isMac { LinesWait() } else { Color.clear.frame(height: 1).onAppear { isAwaited = true } }
        }
    }

    private var isEmpty: Bool { piles.map { $0.offers.isEmpty && $0.lines.isEmpty } ?? false }

    private var list: some View {
        MemoRoll {
            if Taste.isMac { Field($word, say("메모 찾기"), .search).padding(.horizontal, Space.tight).padding(.top, Space.small) }
            if part == .folded, !isEmpty { folded }
            ForEach(piles?.offers ?? []) {
                MemoOffer(memo: $0).padding(.horizontal, pick(Space.tight, Space.medium)).padding(.top, Space.large)
                    .transition(.opacity.combined(with: .scale(scale: 0.98, anchor: .top)))
            }
            Color.clear.frame(height: 10).accessibilityHidden(true)
            ForEach(piles?.lines ?? []) { line in
                switch line {
                case .one(let memo): MemoRow(memo: memo, hand: hand).transition(.asymmetric(insertion: pick(.opacity, unfolds(0)), removal: .opacity))
                case .many(let group, let memos): pile(group, memos)
                }
            }
            if isEmpty {
                Text(word.isEmpty ? none : say("‘\(word)’에 맞는 메모가 없어요")).type(.value).foregroundStyle(Tone.faint)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, Space.medium).padding(.top, 18)
            }
        }
        .animation(isCalm ? nil : Move.list, value: piles)
        .lively(piles)
        .feel(opened)
        .refreshable { await plop.memos.page.reload() }
    }

    private var folded: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.medium) {
            Hint(say("보관한 메모는 plop 이 다시 꺼내지 않아요."))
            Button(say("모두 지우기")) { isClearing = true }
                .buttonStyle(DimStyle()).type(.sub, .semibold).foregroundStyle(Tone.strong)
                .alert(say("보관한 메모를 모두 지울까요?"), isPresented: $isClearing) {
                    Button(say("취소"), role: .cancel) {}
                    Button(say("모두 지우기"), role: .destructive) { plop.clearFoldedMemos() }
                } message: {
                    Text(say("최근 삭제된 항목에서 30일 동안 되살릴 수 있어요."))
                }
        }
        .padding(.horizontal, Space.medium)
        .padding(.top, Space.large)
    }

    @ViewBuilder private func pile(_ group: MemoPage.Group, _ memos: [Memo]) -> some View {
        // 찾는 동안에는 펼쳐 둔다. 찾은 것이 접힌 줄에 숨지 않는다
        let isOpen = opened.contains(group.id) || hand.picked != nil || !word.isEmpty
        RowButton { flip(group.id) } label: {
            MemoLine(title: group.title, sub: group.line, isPile: true) {
                HStack(spacing: Space.tight) {
                    ForEach(memos.prefix(3)) { MemoDot(memo: $0, keepsPlace: true) }
                    if memos.count > 3 { Text("+\(memos.count - 3)").type(.tag).foregroundStyle(Tone.faint) }
                }
                .opacity(isOpen ? 0 : 1)
            } tail: {
                Glyph(.next, 12, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 90 : 0)).padding(.top, 5)
            }
        }
        .accessibilityLabel(say("\(group.title), 메모 \(memos.count)개"))
        .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
        if isOpen {
            ForEach(memos.enumerated(), id: \.element.id) { at, memo in
                MemoRow(memo: memo, hand: hand).padding(.leading, Space.large)
                    .transition(.asymmetric(insertion: unfolds(at), removal: .opacity))
            }
        }
    }

    private func flip(_ id: String) {
        withAnimation(isCalm ? nil : Move.fold(opens: !opened.contains(id))) { if opened.remove(id) == nil { opened.insert(id) } }
    }

    /// 위의 줄부터 차례로 내려온다.
    private func unfolds(_ at: Int) -> AnyTransition {
        isCalm ? .opacity : .opacity.combined(with: .move(edge: .top)).animation(Move.fold(opens: true).delay(0.04 * Double(at % 6)))
    }

    private func sift(_ page: MemoPage) {
        var turn = Transaction()
        turn.disablesAnimations = piles == nil && !isAwaited
        withTransaction(turn) { piles = MemoPiles(page, part.holds, word: word) }
    }

    private var none: String {
        switch part {
        case .kept, .found:
            pick(
                say("링크를 보내거나 아래에 적어 보세요. 읽어 보고 생각을 적어 둘게요."),
                say("오른쪽 위 +를 눌러 링크나 생각을 적어 보세요. 읽어 보고 생각을 적어 둘게요."))
        case .applied: say("아직 적용한 메모가 없어요. AI에게 맡긴 메모가 여기에 모여요.")
        case .folded: say("보관한 메모가 없어요.")
        }
    }
}

/// 여러 개 고르는 동안 아래에 뜨는 단추들.
struct MemoPickBar: View {
    let picked: Set<Int>
    let isFolded: Bool
    let hand: Hand
    @Environment(Plop.self) private var plop

    var body: some View {
        GlassGroup {
            if isFolded {
                GlassButton(.unarchive, say("다시 담기")) { finish { picked.forEach { plop.press(memo: $0, .unfold) } } }
            } else {
                GlassButton(.pin, say("고정")) { finish { picked.forEach { plop.pin(memo: $0, true) } } }
                GlassButton(.archive, say("보관")) { finish { plop.fold(memos: picked.sorted()) } }
            }
            GlassButton(.trash, say("삭제")) { finish { plop.delete(memos: picked.sorted()) } }
        }
        .disabled(picked.isEmpty)
        .padding(.vertical, Space.small)
    }

    private func finish(_ act: () -> Void) {
        act()
        hand.picked = nil
    }
}
