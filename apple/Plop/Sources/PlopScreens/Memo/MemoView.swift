import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메모 하나: 적은 말, plop 이 읽은 것과 생각, 이 메모로 할 것.
public struct MemoView: View {
    private let id: Int
    @State private var hand = Hand()
    /// 이 메모로 맡긴 말. 어느 스레드가 됐는지 알게 되면 그리로 간다.
    @State private var sent: Line?
    /// 보는 동안 지워졌다. 되돌리면 다시 보인다.
    @State private var isGone = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave
    @Environment(\.openURL) private var open

    public init(_ id: Int) { self.id = id }

    public var body: some View {
        let shelf = plop.memos.open(id)
        Leaf(sayOne("메모"), .own, kicker: shelf.value?.project, width: Extent.reading) {
            if isGone {
                Blank(say("이 메모는 이제 없어요"), .memo).frame(maxHeight: .infinity, alignment: .top)
            } else {
                Loaded(shelf) { memo in
                    Column(width: Extent.reading, gap: Space.wide) { MemoBody(memo: memo, hand: hand) }
                        .bottomBar { WriteBar(.memo(id), say("이 메모로 할 일을 적어 주세요")) { sent = $0 } }
                } wait: {
                    MemoWait()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        } tail: {
            if let memo = shelf.value, !isGone {
                BarMenu(.dots, say("더 보기")) {
                    MemoMenu(memo: memo, plop: plop, open: open, rename: { hand.take(id, .rename) }, ask: { hand.take(id, $0) }, gone: { leave?() }).groups
                }
                .popup(hand.isOpen(on: id)) { MemoPanel(memo: memo, deed: hand.deed(on: id)) }
            }
        }
        .task(id: shelf.value?.isFresh) { if shelf.value?.isFresh == true { plop.press(memo: id, .seen) } }
        .onChange(of: isListed) {
            isGone = !isListed
            if isGone { leave?() }
        }
        .onChange(of: sent.flatMap { plop.landed[$0.id] }) { _, thread in
            guard let thread else { return }
            sent = nil
            go(.thread(thread))
        }
    }

    /// 옆의 목록에서 지운 것도 알아챈다.
    private var isListed: Bool { plop.memos.page.value?.items.contains { $0.id == id } == true }
}

private struct MemoWait: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Space.large) {
            Skeleton(width: 220, height: 20)
            ForEach(0..<4, id: \.self) { _ in Skeleton(height: 13) }
        }
        .frame(maxWidth: Extent.reading)
        .padding(Space.side)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }
}

private struct MemoBody: View {
    let memo: Memo
    let hand: Hand
    @Environment(Plop.self) private var plop

    var body: some View {
        MemoTop(memo: memo, hand: hand)
        if memo.said != nil || memo.note != nil || memo.kind == .note { MemoWords(memo: memo) }
        if !shows.isEmpty { ShowStrip(shows: shows, bleed: Space.side) }
        MemoThought(memo: memo)
        if !memo.ideas.isEmpty { MemoIdeas(memo: memo) }
        MemoKin(memo: memo)
        MemoTalk(memo: memo)
        if !past.isEmpty {
            Fold(say("그동안 있었던 일 \(past.count)가지")) {
                VStack(alignment: .leading, spacing: 6) { ForEach(past) { Text($0.text).type(.sub).foregroundStyle(Tone.muted) } }
            }
        }
    }

    private var shows: [Show] { memo.files.compactMap { file in file.media.map { Show(file.kind, $0, name: file.name) } } }

    /// 주고받은 말은 위에 따로 있어 기록에서는 뺀다.
    private var past: [Memo.Entry] {
        let said = Set(memo.lines.map(\.text))
        return memo.log.filter { entry in !said.contains { entry.text.hasSuffix($0) } }
    }
}

/// 어디서 왔는지와 이름.
private struct MemoTop: View {
    let memo: Memo
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if hand.deed(on: memo.id) == .rename {
                RenameField(memo.title, done: hand.drop) { plop.rename(memo: memo.id, $0) }
            } else {
                Text(memo.title).type(.title).foregroundStyle(Tone.strong).textSelection(.enabled).accessibilityAddTraits(.isHeader)
            }
            if let from { Text(from).type(.sub).foregroundStyle(Tone.faint) }
            if let url = memo.url { GlassButton(say("원본 열기"), .open, size: .small) { open(url) }.padding(.top, Space.small) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, Space.small)
    }

    private var from: String? {
        let parts = [memo.isFound ? say("plop 이 찾아 왔어요") : nil, memo.kind == .note ? nil : memo.source].compactMap(\.self)
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

/// 내가 적은 말. 그 자리에서 고치고, 칸을 떠나면 저절로 남는다.
/// 치는 동안에는 보내지 않는다. 글이 바뀔 때마다 plop 이 처음부터 다시 읽기 때문이다.
private struct MemoWords: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @State private var isTyping = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Editor($text, say("적어 둘 말"), lines: 1...14, step: .row, focus: $isTyping)
                .padding(.horizontal, Space.card)
                .padding(.vertical, Space.medium)
                .background(Tone.fill, in: .bubble)
                .focusRing(isTyping, Bubble())
            if isTyping, text != saved { Hint(say("칸을 떠나면 저절로 저장하고, 바뀐 글을 plop 이 다시 읽어요")) }
        }
        .onAppear { text = saved }
        .onChange(of: saved) { old, new in if text == old { text = new } }
        .onChange(of: isTyping) { if !isTyping { save() } }
        .onDisappear(perform: save)
    }

    private var saved: String { memo.said ?? memo.note ?? "" }

    private func save() {
        let new = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !new.isEmpty else { return text = saved }
        if new != saved { plop.write(memo: memo.id, new) }
    }
}

/// 같은 이야기의 다른 메모.
private struct MemoKin: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let kin = memo.group.map { group in plop.memos.page.value?.items.filter { $0.group == group && $0.id != memo.id } ?? [] } ?? []
        if !kin.isEmpty {
            VStack(alignment: .leading, spacing: Space.small) {
                SectionHead(say("비슷한 메모"))
                Rows {
                    ForEach(kin) { other in
                        Row(other.title, sub: other.line, opens: true, action: { go(.memo(other.id)) }) { RowIcon(other.kind.icon) } tail: { EmptyView() }
                    }
                }
            }
        }
    }
}
