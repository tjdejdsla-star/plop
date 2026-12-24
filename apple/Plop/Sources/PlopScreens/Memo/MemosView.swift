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
    @Environment(Plop.self) private var plop

    public init() {
        #if DEBUG
        _part = State(initialValue: UserDefaults.standard.string(forKey: "part").flatMap(Part.init) ?? .kept)
        #endif
    }

    public var body: some View {
        Leaf(hand.picked.map { say("\($0.count)개 고름") } ?? say("메모"), .plain) {
            content
                .id(part)
                .topBar { head }
                .bottomBar { bar }
        } tail: {
            if hand.picked != nil {
                BarButton(.check, say("마치기")) { hand.picked = nil }
            } else if part != .found, hasRows {
                BarMenu(.dots, say("더 보기")) { menu }
            }
        }
        .task { await plop.memos.page.watch() }
        .task { await plop.memos.tips.watch() }
        .onChange(of: part) { hand.picked = nil }
    }

    @ViewBuilder private var content: some View {
        if part == .found { TipList() } else { MemoList(part: part, hand: hand) }
    }

    @ViewBuilder private var bar: some View {
        if let picked = hand.picked {
            MemoPickBar(picked: picked, isFolded: part == .folded, hand: hand)
        } else if part == .kept {
            MemoPad()
        }
    }

    private var head: some View {
        Chooser($part, Part.allCases.map { Choice($0, $0.name, count: count($0)) })
            .frame(maxWidth: Extent.home, alignment: .leading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, 6)
    }

    /// 봐야 할 것이 있는 칸에만 수를 적는다.
    private func count(_ part: Part) -> Int {
        switch part {
        case .kept: plop.memos.page.value?.items.count { $0.state == .out } ?? 0
        case .found: plop.memos.tips.value?.fresh.count { !$0.isSeen } ?? 0
        case .applied, .folded: 0
        }
    }

    private var hasRows: Bool { plop.memos.page.value?.items.contains { part.holds($0) } ?? false }

    private var menu: [[MenuItem]] {
        [
            [MenuItem(say("여러 개 고르기"), .check) { hand.picked = [] }],
            part == .folded ? [MenuItem(say("모두 지우기"), .trash) { plop.clearFoldedMemos() }] : [],
        ]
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
            holds(memo) && (sift?.finds(Sift.Hay(memo.title, memo.line, memo.said, memo.project, memo.source, memo.tags.joined(separator: " "))) ?? true)
        }
        // 찾을 때는 묶거나 위로 올리지 않는다. 찾은 것이 그대로 보여야 한다
        guard sift == nil else {
            lines = rows.map(Line.one)
            return
        }
        offers = rows.filter { $0.state == .out }
        let pinned = rows.filter { $0.state != .out && $0.isPinned }
        let rest = rows.filter { $0.state != .out && !$0.isPinned }
        lines = pinned.map(Line.one) + Self.bundled(rest, page.groups)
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

private struct MemoList: View {
    let part: MemosView.Part
    let hand: Hand
    @Environment(Plop.self) private var plop
    @State private var word = ""
    @State private var piles = MemoPiles()
    @State private var opened: Set<String> = []

    var body: some View {
        Loaded(plop.memos.page) { page in
            Group {
                if page.items.contains(where: part.holds) { list } else { none }
            }
            .onChange(of: page, initial: true) { sift(page) }
            .onChange(of: word) { sift(page) }
        } wait: {
            LinesWait()
        }
    }

    private var list: some View {
        Lines {
            Field($word, say("메모 찾기"), .search).padding(.horizontal, Space.tight).padding(.vertical, Space.small)
            if part == .folded { Hint(say("보관한 메모는 plop 이 다시 꺼내지 않아요")).padding(.horizontal, Space.medium).padding(.bottom, Space.small) }
            ForEach(piles.offers) { MemoOffer(memo: $0).padding(.horizontal, Space.tight).padding(.bottom, Space.medium) }
            ForEach(piles.lines) { line in
                switch line {
                case .one(let memo): MemoRow(memo: memo, hand: hand)
                case .many(let group, let memos): pile(group, memos)
                }
            }
            if piles.offers.isEmpty, piles.lines.isEmpty, !word.isEmpty { Blank(say("“\(word)”에 맞는 메모가 없어요"), .search) }
        }
        .refreshable { await plop.memos.page.reload() }
    }

    @ViewBuilder private func pile(_ group: MemoPage.Group, _ memos: [Memo]) -> some View {
        let isOpen = opened.contains(group.id) || hand.picked != nil
        Row(group.title, sub: say("비슷한 메모 \(memos.count)개"), action: { flip(group.id) }) {
            MemoFace(icon: .steps, picture: nil)
        } tail: {
            Glyph(.down, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
        }
        .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
        if isOpen { ForEach(memos) { MemoRow(memo: $0, hand: hand).padding(.leading, Space.wide) } }
    }

    private func flip(_ id: String) {
        withAnimation(Move.small) { if opened.remove(id) == nil { opened.insert(id) } }
    }

    private func sift(_ page: MemoPage) { piles = MemoPiles(page, part.holds, word: word) }

    private var none: some View {
        Group {
            switch part {
            case .kept, .found:
                Blank(say("아직 메모가 없어요"), .memo, sub: say("링크를 보내거나 아래에 적어 보세요. 읽어 보고 생각을 적어 둘게요")) {
                    GlassButton(say("메모 쓰기"), .write, .main) { plop.pens[MemoPad.target].isTyping = true }
                }
            case .applied: Blank(say("적용한 메모가 없어요"), .check, sub: say("메모에서 적용하기를 누르면 스레드로 맡기고 여기에 모아 둬요"))
            case .folded: Blank(say("보관한 메모가 없어요"), .archive, sub: say("지우기는 아까운 메모를 보관해 두면 목록이 가벼워져요"))
            }
        }
        .frame(maxHeight: .infinity, alignment: .top)
    }
}

/// 여러 개 고르는 동안 아래에 뜨는 단추들.
private struct MemoPickBar: View {
    let picked: Set<Int>
    let isFolded: Bool
    let hand: Hand
    @Environment(Plop.self) private var plop

    var body: some View {
        GlassGroup {
            if isFolded {
                GlassButton(.undo, say("다시 담기")) { finish { picked.forEach { plop.press(memo: $0, .unfold) } } }
            } else {
                GlassButton(.pin, say("고정")) { finish { picked.forEach { plop.pin(memo: $0, true) } } }
                GlassButton(.archive, say("보관")) { finish { plop.fold(memos: picked.sorted()) } }
            }
            GlassButton(.trash, say("지우기")) { finish { plop.delete(memos: picked.sorted()) } }
        }
        .disabled(picked.isEmpty)
        .padding(.vertical, Space.small)
    }

    private func finish(_ act: () -> Void) {
        act()
        hand.picked = nil
    }
}
