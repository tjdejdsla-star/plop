import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메모 하나: 적은 말, plop 이 읽은 것과 생각, 이 메모로 할 것. 아래에서는 생각을 덧붙인다.
public struct MemoView: View {
    private let id: Int
    @State private var hand = Hand()
    /// 아래 칸이 덧붙이는 말이 아니라 맡길 일을 받는 중.
    @State private var isAsking = false
    /// 이 메모로 맡긴 말. 어느 스레드가 됐는지 알게 되면 그리로 간다.
    @State private var sent: Line?
    @State private var place = ScrollPosition()
    /// 보는 동안 지워졌다. 되돌리면 다시 보인다.
    @State private var isGone = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave
    @Environment(\.openURL) private var open

    public init(_ id: Int) { self.id = id }

    public var body: some View {
        let shelf = plop.memos.open(id)
        Leaf(shelf.value?.title ?? say("메모"), .own, back: say("메모"), width: Extent.reading) {
            if isGone {
                Blank(say("이 메모는 이제 없어요"), .memo).frame(maxHeight: .infinity, alignment: .top)
            } else {
                Loaded(shelf) { memo in
                    Column(width: Extent.reading) { MemoBody(memo: memo, hand: hand) }
                        .toBottom($place, from: .top)
                        .bottomBar { bar }
                        // 덧붙인 말도 그 답도 맨 아래에 놓인다
                        .onChange(of: memo.lines.count) { withAnimation(.easeOut(duration: 0.3)) { place.scrollTo(edge: .bottom) } }
                } wait: {
                    MemoWait()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        } tail: {
            if let memo = shelf.value, !isGone {
                BarMenu(.dots, say("더 보기"), isBare: true) { menu(memo) }
                    .popup(hand.isPanel(on: id)) { MemoPanel(memo: memo, deed: hand.deed(on: id)) }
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

    @ViewBuilder private var bar: some View {
        if isAsking {
            WriteBar(.memo(id), say("이 메모로 할 일을 적어 주세요")) {
                sent = $0
                isAsking = false
            }
        } else {
            NoteBar(memo: id)
        }
    }

    private func menu(_ memo: Memo) -> [[MenuItem]] {
        let ask = isAsking
            ? MenuItem(say("생각 덧붙이기"), .talk) { isAsking = false } : MenuItem(say("이 메모로 일 맡기기"), .spark) { isAsking = true }
        return MemoMenu(
            memo: memo, plop: plop, open: open, rename: { hand.take(id, .note) }, renames: say("고치기"), ask: { hand.take(id, $0) }, gone: { leave?() }
        ).groups + (Novel.menus.isIn ? [[ask]] : [])
    }

    /// 옆의 목록에서 지운 것도 알아챈다.
    private var isListed: Bool { plop.memos.page.value?.items.contains { $0.id == id } == true }
}

private extension Hand {
    /// 판을 띄우는 것이면 참. 고치기는 판이 아니라 그 자리에서 한다.
    func isPanel(on row: Int) -> Binding<Bool> {
        let open = isOpen(on: row)
        return Binding { open.wrappedValue && self.deed(on: row) != .note } set: { open.wrappedValue = $0 }
    }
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

    var body: some View {
        if hand.deed(on: memo.id) == .note { MemoEdit(memo: memo, done: hand.drop) } else { MemoTop(memo: memo) }
        if !shows.isEmpty {
            MemoCap(say("붙인 것"), top: 24)
            MemoFiles(shows: shows)
        }
        MemoThought(memo: memo)
        if memo.state != .applied, !memo.ideas.isEmpty { MemoIdeas(memo: memo) }
        MemoKin(memo: memo)
        if !past.isEmpty { MemoPast(entries: past) }
        MemoTalk(memo: memo)
    }

    private var shows: [Show] { memo.files.compactMap { file in file.media.map { Show(file.kind, $0, name: file.name) } } }

    /// 주고받은 말은 따로 있어 기록에서는 뺀다.
    private var past: [Memo.Entry] {
        let said = Set(memo.lines.map(\.text))
        return memo.log.filter { entry in !said.contains { entry.text.hasSuffix($0) } }
    }
}

/// 메모 안의 구획 이름.
struct MemoCap: View {
    private let words: String
    private let top: CGFloat

    init(_ words: String, top: CGFloat = 30) { (self.words, self.top) = (words, top) }

    var body: some View {
        Text(words).type(pick(.sub, .tag), .semibold).foregroundStyle(Tone.faint)
            .padding(.top, top).padding(.bottom, 10).accessibilityAddTraits(.isHeader)
    }
}

/// 어디서 왔는지와 이름, 내가 적은 말.
private struct MemoTop: View {
    let memo: Memo
    @Environment(\.openURL) private var open

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.small) {
                Text(from).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
                Spacer(minLength: 0)
                if let url = memo.url { GlassButton(say("원본"), size: .small) { open(url) } }
            }
            .frame(minHeight: pick(28, memo.url == nil ? nil : 44))
            Text(memo.title).type(.title).foregroundStyle(Tone.strong).textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true).padding(.top, 6).accessibilityAddTraits(.isHeader)
            if let said, said != memo.title {
                Text(said).type(.value).foregroundStyle(Tone.muted).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true).padding(.top, 10)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, pick(Space.small, -Space.tight))
    }

    private var said: String? { memo.said ?? memo.note }

    private var from: String {
        if memo.isFound { return [say("plop 이 찾아 옴"), memo.source].compactMap(\.self).joined(separator: " · ") }
        switch memo.kind {
        case .youtube: return say("유튜브")
        case .instagram: return say("인스타그램")
        case .pinterest: return say("핀터레스트")
        case .note: return say("직접 적음")
        case .web: return memo.source ?? (memo.url == nil ? say("직접 적음") : say("웹"))
        }
    }
}

/// 이름과 적은 말을 고친다. 글이 바뀌면 plop 이 처음부터 다시 읽어서, 치는 동안에는 보내지 않는다.
private struct MemoEdit: View {
    let memo: Memo
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var title = ""
    @State private var text = ""
    @State private var isTyping = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Field($title, say("제목"))
            Editor($text, memo.kind == .note ? say("적어 둘 말") : say("함께 적은 말"), lines: 3...14, step: .row, focus: $isTyping)
                .padding(.horizontal, 14).padding(.vertical, Space.medium).plate()
            Hint(say("글을 고치면 plop 이 다시 읽어요"))
            Pills {
                GlassButton(say("취소"), action: done)
                GlassButton(say("저장"), nil, .main, action: save).disabled(title.allSatisfy(\.isWhitespace))
            }
        }
        .padding(.top, Space.small)
        .onAppear { (title, text, isTyping) = (memo.title, saved, true) }
    }

    private var saved: String { memo.said ?? memo.note ?? "" }

    private func save() {
        let name = title.trimmingCharacters(in: .whitespacesAndNewlines), words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if name != memo.title { plop.rename(memo: memo.id, name) }
        if !words.isEmpty, words != saved { plop.write(memo: memo.id, words) }
        done()
    }
}

/// 붙인 사진과 파일. 누르면 크게.
struct MemoFiles: View {
    let shows: [Show]
    @Environment(\.go) private var go

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Space.small) {
                ForEach(shows) { show in
                    Button { go(.show(show)) } label: { MemoFace(icon: show.kind.icon, picture: show.isPicture ? show.media?.path : nil) }
                        .buttonStyle(DimStyle()).accessibilityLabel(show.name ?? show.kind.name)
                }
            }
        }
        .scrollIndicators(.never)
        .scrollClipDisabled()
    }
}

/// 그림이 있으면 그림, 없으면 갈래의 그림을 담은 네모.
private struct MemoFace: View {
    let icon: Icon
    let picture: String?
    @State private var isLost = false
    private let side: CGFloat = 76

    var body: some View {
        if let picture, !isLost {
            Photo(picture, width: side, height: side, radius: Round.small) { isLost = true }
        } else {
            Glyph(icon, 22, .light).foregroundStyle(Tone.muted)
                .frame(width: side, height: side)
                .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.small, style: .continuous))
        }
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
            MemoCap(say("비슷한 메모")).padding(.bottom, -Space.small)
            Rows {
                ForEach(kin) { other in Row(other.title, sub: other.line, opens: true, action: { go(.memo(other.id)) }) }
            }
        }
    }
}

/// plop 이 이 메모를 다시 본 때들. 맨 끝이 가장 요즘 것이다.
private struct MemoPast: View {
    let entries: [Memo.Entry]

    var body: some View {
        MemoCap(say("다시 본 기록"))
        ForEach(entries) { entry in
            let isLast = entry.id == entries.last?.id
            HStack(alignment: .top, spacing: Space.medium) {
                Circle().fill(isLast ? Tone.strong : Tone.trace).frame(width: isLast ? 9 : 5, height: isLast ? 9 : 5).padding(.top, isLast ? 5 : 7)
                    .frame(maxHeight: .infinity, alignment: .top)
                    .background(alignment: .top) { if !isLast { Rectangle().fill(Tone.line).frame(width: 1).padding(.top, Space.small) } }
                    .frame(width: 10)
                Text(entry.text).type(.value).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
                    .padding(.bottom, isLast ? 0 : 14)
            }
        }
    }
}
