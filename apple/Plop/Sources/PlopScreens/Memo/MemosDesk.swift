#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 메모 목록: plop 의 제안, 찾아 온 것, 담아 둔 것, 적용한 것을 이어서 보고, 보관한 것은 맨 아래에 접어 둔다.
struct MemosDesk: View {
    @State private var hand = Hand()
    @State private var stacks = MemoStacks()
    @State private var word = ""
    @State private var isFinding = false
    @State private var isTyping = false
    @State private var isOldOpen = false
    @Environment(Plop.self) private var plop

    private struct Source: Equatable {
        let page: MemoPage?
        let tips: TipPage?
        let word: String
    }

    var body: some View {
        VStack(spacing: 0) {
            DeskListHead(hand.picked.map { say("\($0.count)개 고름") } ?? say("메모")) {
                if hand.picked == nil {
                    DeskMenu(.dots, say("더 보기")) { menu }
                } else {
                    DeskButton(.check, say("마치기")) { hand.picked = nil }
                }
            }
            if isFinding { find } else { MemoJot() }
            ScrollView { rows.padding(.bottom, 24) }
            if let picked = hand.picked { MemoPickBar(picked: picked, isFolded: stacks.areFolded(picked), hand: hand) }
        }
        .padding(.leading, 4)
        .task { await plop.memos.page.watch() }
        .task { await plop.memos.tips.watch() }
        .onChange(of: Source(page: plop.memos.page.value, tips: plop.memos.tips.value, word: word), initial: true) { _, now in
            stacks = MemoStacks(now.page, now.tips, word: now.word)
        }
        .picks(among: stacks.places)
    }

    private var menu: [[MenuItem]] {
        [[
            MenuItem(say("찾기"), .search) { (isFinding, isTyping) = (true, true) },
            MenuItem(say("여러 개 고르기"), .check) { hand.picked = [] },
        ]]
    }

    private var find: some View {
        HStack(spacing: 4) {
            Field($word, say("메모 찾기"), .search, focus: $isTyping)
            DeskButton(.close, say("닫기"), size: 11, side: 27) { (word, isFinding, isTyping) = ("", false, false) }
        }
        .padding(.horizontal, 6)
        .padding(.bottom, 2)
    }

    private var rows: some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            if plop.memos.page.value == nil, plop.memos.page.fault != nil {
                DeskNone(say("불러오지 못했어요")) { plop.memos.page.refresh() }
            }
            if !word.isEmpty, stacks.isEmpty { DeskNone(say("‘\(word)’에 맞는 메모가 없어요")) }
            section(say("plop 의 제안"), stacks.offers)
            if !stacks.found.isEmpty { DeskCap(say("찾아 온 것")) }
            ForEach(stacks.found) { TipDeskRow(tip: $0) }
            section(say("담아 둠"), stacks.kept)
            section(say("적용함"), stacks.applied)
            if word.isEmpty { more.padding(.top, 14) }
            old
        }
    }

    @ViewBuilder private func section(_ name: String, _ memos: [Memo]) -> some View {
        if !memos.isEmpty { DeskCap(name) }
        ForEach(memos) { MemoDeskRow(memo: $0, hand: hand) }
    }

    private var more: some View {
        let isBusy = plop.memos.tips.value?.isBusy == true
        return DeskOption(isBusy ? say("찾는 중") : say("plop 이 찾아 오기"), .spark) { plop.findTips() }.disabled(isBusy)
    }

    @ViewBuilder private var old: some View {
        let count = stacks.folded.count + stacks.hidden.count
        if count > 0 {
            let isOpen = isOldOpen || !word.isEmpty
            DeskOption(say("보관"), .archive, count: count, isOpen: isOpen) { isOldOpen.toggle() }
            if isOpen {
                ForEach(stacks.folded) { MemoDeskRow(memo: $0, hand: hand) }
                if !stacks.hidden.isEmpty { DeskCap(say("관심 없음")) }
                ForEach(stacks.hidden) { TipDeskRow(tip: $0) }
                if stacks.folded.count > 1, word.isEmpty { ClearOld() }
            }
        }
    }
}

/// 보관한 것을 한 번에 지운다. 여럿이라 한 번 묻는다.
private struct ClearOld: View {
    @Environment(Plop.self) private var plop
    @State private var isAsking = false

    var body: some View {
        DeskOption(say("보관한 메모 모두 지우기"), .trash) { isAsking = true }
            .alert(say("보관한 메모를 모두 지울까요?"), isPresented: $isAsking) {
                Button(say("취소"), role: .cancel) {}
                Button(say("모두 지우기"), role: .destructive) { plop.clearFoldedMemos() }
            } message: {
                Text(say("최근 삭제된 항목에서 30일 동안 되살릴 수 있어요."))
            }
    }
}

/// 목록에 놓을 차례. 새 생각이 있는 것과 새로 담은 것이 위다.
struct MemoStacks: Equatable {
    private(set) var offers: [Memo] = []
    private(set) var found: [Tip] = []
    private(set) var kept: [Memo] = []
    private(set) var applied: [Memo] = []
    private(set) var folded: [Memo] = []
    private(set) var hidden: [Tip] = []
    /// 처음에 고르거나, 지운 뒤에 옮겨 갈 수 있는 줄들.
    private(set) var places: [Place] = []

    var isEmpty: Bool { places.isEmpty && folded.isEmpty && hidden.isEmpty }

    init() {}

    init(_ page: MemoPage?, _ tips: TipPage?, word: String) {
        let sift = Sift(word)
        let all = (page?.items ?? [])
            .filter { memo in
                sift?.finds(Sift.Hay(memo.title, memo.line, memo.said, memo.project, memo.source, memo.tags.joined(separator: " "))) ?? true
            }
            .sorted { one, other in
                if one.isPinned != other.isPinned { return one.isPinned }
                return one.isFresh == other.isFresh ? one.id > other.id : one.isFresh
            }
        let sifted = { (tips: [Tip]?) in (tips ?? []).filter { sift?.finds(Sift.Hay($0.title, $0.why, $0.step, $0.source)) ?? true } }
        offers = all.filter { $0.state == .out }
        kept = all.filter { [.kept, .reading].contains($0.state) }
        applied = all.filter { $0.state == .applied }
        folded = all.filter { $0.state == .folded }
        (found, hidden) = (sifted(tips?.fresh), sifted(tips?.hidden))
        // 찾아 온 것이 먼저 오면 그 첫 줄이 골라진다. 제안이 맨 위라 메모를 기다린다
        guard page != nil else { return }
        places = offers.map { .memo($0.id) } + found.map { .tip($0.id) } + (kept + applied).map { .memo($0.id) }
    }

    /// 고른 것이 모두 보관한 것인가. 그러면 다시 담기를 권한다.
    func areFolded(_ ids: Set<Int>) -> Bool { !ids.isEmpty && ids.isSubset(of: folded.map(\.id)) }
}

private struct MemoDeskRow: View {
    let memo: Memo
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.here) private var here
    @Environment(\.openURL) private var open

    var body: some View {
        if hand.deed(on: memo.id) == .rename {
            RenameField(memo.title, done: hand.drop) { plop.rename(memo: memo.id, $0) }
        } else {
            DeskItem(memo.title, sub: sub, chosen: hand.picked?.contains(memo.id) ?? (here == .memo(memo.id)), action: press) {
                if memo.isPinned { Glyph(.pin, 11).foregroundStyle(Tone.trace).accessibilityLabel(say("고정")) }
                if let day = memo.reminder?.day(in: plop) { Text(day).type(12).foregroundStyle(Tone.faint).lineLimit(1).fixedSize() }
                sign
            }
            .heldMenu { menu }
            .popup(hand.isOpen(on: memo.id)) { MemoPanel(memo: memo, deed: hand.deed(on: memo.id)) }
        }
    }

    @ViewBuilder private var sign: some View {
        if let picked = hand.picked {
            PickMark(on: picked.contains(memo.id))
        } else if memo.state == .reading {
            PlopDesign.Mark.running.frame(width: 14)
        } else if memo.isFresh {
            PlopDesign.Mark.fresh.frame(width: 14)
        }
    }

    private var sub: String? {
        memo.state == .reading ? say("읽고 있어요") : memo.line ?? memo.gist ?? memo.said ?? memo.source
    }

    private func press() { if hand.picked == nil { go(.memo(memo.id)) } else { hand.toggle(memo.id) } }

    private var menu: [[MenuItem]] {
        MemoMenu(memo: memo, plop: plop, open: open, rename: { hand.take(memo.id, .rename) }) { hand.take(memo.id, $0) }.groups
            + [[MenuItem(say("여러 개 고르기"), .check) { hand.picked = [memo.id] }]]
    }
}

private struct TipDeskRow: View {
    let tip: Tip
    @Environment(\.go) private var go
    @Environment(\.here) private var here

    var body: some View { DeskItem(tip.title, sub: tip.why, chosen: here == .tip(tip.id)) { go(.tip(tip.id)) } }
}

/// 목록 맨 위의 적는 칸. Enter 로 담고 담은 메모를 바로 연다. 쓰던 글은 다른 데를 보고 와도 남는다.
private struct MemoJot: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var isSending = false

    var body: some View {
        @Bindable var pen = plop.pens[NewMemo.target]
        VStack(alignment: .leading, spacing: 6) {
            Tray(pen: pen)
            HStack(alignment: .top, spacing: 8) {
                Group { if isSending { PlopDesign.Mark.running } else { MemoAdd(pen: pen) } }.frame(width: 14, height: 36)
                Editor($pen.text, say("링크나 생각 적기"), lines: 1...6, step: .row, focus: $pen.isTyping, send: put) { Clip(pen: pen, plop: plop).take($0) }
                    .disabled(isSending)
                    // 글이 그림과 같은 높이에 온다
                    .padding(.top, 9.5)
                    .padding(.bottom, 6.5)
            }
            .padding(.horizontal, 12)
            .background(Tone.hover, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        }
        .padding(.horizontal, 6)
        .padding(.bottom, 2)
        .takesDrops(pen, plop)
        .tellsRefusal(pen)
    }

    /// 담기지 않았으면 쓴 것을 그대로 둔다.
    private func put() {
        let pen = plop.pens[NewMemo.target]
        guard pen.isReady, !isSending else { return }
        let files = pen.files
        isSending = true
        Task {
            if let new = await plop.add(memo: pen.text.trimmingCharacters(in: .whitespacesAndNewlines), url: nil, files: files.map(\.file)) {
                pen.text = ""
                files.forEach { pen.detach($0.id) }
                go(.memo(new.id))
            }
            isSending = false
        }
    }
}
#endif
