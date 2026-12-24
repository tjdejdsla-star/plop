#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 메모 한 장: 적은 말, plop 의 생각, 다른 데에 쓰는 생각, 함께 모은 것, 덧붙인 말.
struct MemoDesk: View {
    let id: Int
    @State private var hand = Hand()
    /// 아래 칸이 덧붙이는 말이 아니라 맡길 일을 받는 중.
    @State private var isAsking = false
    /// 이 메모로 맡긴 말. 어느 스레드가 됐는지 알게 되면 그리로 간다.
    @State private var sent: Line?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave
    @Environment(\.openURL) private var open

    init(_ id: Int) { self.id = id }

    var body: some View {
        let shelf = plop.memos.open(id)
        Group {
            if let memo = shelf.value, !isGone {
                if hand.deed(on: id) == .note { MemoDeskEdit(memo: memo, done: hand.drop) } else { doc(memo) }
            } else {
                DeskBlank(isGone || shelf.fault != nil ? say("지운 메모예요") : "")
            }
        }
        .task { await shelf.watch() }
        .task(id: shelf.value?.isFresh) { if shelf.value?.isFresh == true { plop.press(memo: id, .seen) } }
        .onChange(of: isGone) { if isGone { leave?() } }
        .onChange(of: sent.flatMap { plop.landed[$0.id] }) { _, thread in
            guard let thread else { return }
            sent = nil
            go(.thread(thread))
        }
    }

    /// 보는 동안 옆의 목록에서 지운 것도 알아챈다.
    private var isGone: Bool { plop.memos.page.value.map { page in !page.items.contains { $0.id == id } } ?? false }

    private func doc(_ memo: Memo) -> some View {
        DeskDoc(memo.title) {
            MemoSteps(memo: memo)
            DeskMore { menu(memo) }
                .popup(Binding { panel != nil } set: { if !$0 { hand.drop() } }) { MemoPanel(memo: memo, deed: panel) }
        } main: {
            MemoDeskBody(memo: memo)
        } dock: {
            if isAsking {
                WriteBar(.memo(id), say("이 메모로 할 일을 적어 주세요")) {
                    sent = $0
                    isAsking = false
                }
            } else if memo.state != .reading {
                DeskAsk(say("생각 덧붙이기")) { await plop.add(words: $0, to: id) }
            }
        }
    }

    /// 메뉴 옆에 띄울 판. 고치기는 판이 아니라 그 자리에서 한다.
    private var panel: ThreadDeed.Kind? { hand.deed(on: id).flatMap { $0 == .note ? nil : $0 } }

    private func menu(_ memo: Memo) -> [[MenuItem]] {
        let ask = isAsking
            ? MenuItem(say("생각 덧붙이기"), .talk) { isAsking = false } : MenuItem(say("이 메모로 일 맡기기"), .spark) { isAsking = true }
        return MemoMenu(memo: memo, plop: plop, open: open, rename: { hand.take(id, .note) }, renames: say("고치기")) { hand.take(id, $0) }.groups + [[ask]]
    }
}

/// 제목 오른쪽의 다음 걸음. 으뜸이 오른쪽 끝이다.
private struct MemoSteps: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        switch memo.state {
        case .reading: EmptyView()
        case .folded: DeskPill(say("다시 담기"), isMain: true) { plop.press(memo: memo.id, .unfold) }
        case .applied: if let thread = memo.thread { DeskPill(say("스레드 열기"), isMain: true) { go(.thread(thread)) } }
        case .out, .kept:
            if memo.step != nil {
                if memo.reminder == nil {
                    DeskPill(say("내일 알려 주기"), isMain: memo.isMine) { plop.tell(memo: API.remind(memo: memo.id, ""), saying: say("내일 알려 드릴게요")) }
                }
                if !memo.isMine { DeskPill(memo.act ?? say("적용하기"), isMain: true) { plop.tell(memo: API.apply(memo: memo.id), saying: say("맡겼어요")) } }
            }
        }
    }
}

private struct MemoDeskBody: View {
    let memo: Memo
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if let said, bare(said) != bare(memo.title) {
            Text(said).lineSpacing(6).fixedSize(horizontal: false, vertical: true).textSelection(.enabled).padding(.top, 14)
        }
        if !shows.isEmpty { MemoFiles(shows: shows).padding(.top, 14) }
        facts
        thought
        if memo.state != .applied { ideas }
        let kin = memo.group.map { group in plop.memos.page.value?.items.filter { $0.group == group && $0.id != memo.id && $0.state != .folded } ?? [] } ?? []
        DeskRows(say("함께 모은 것")) {
            ForEach(kin) { other in DeskGo { go(.memo(other.id)) } label: { Text(other.title).lineLimit(1) } }
        }
        if manner == .detail { DeskRows(say("다시 본 기록")) { ForEach(past) { DeskTell($0.text) } } }
        MemoDeskTalk(memo: memo)
    }

    private var said: String? { memo.said ?? memo.note }
    private func bare(_ text: String) -> String { text.filter { !$0.isWhitespace && $0 != "." } }
    private var shows: [Show] { memo.files.compactMap { file in file.media.map { Show(file.kind, $0, name: file.name) } } }

    /// 주고받은 말은 따로 있어 기록에서는 뺀다.
    private var past: [Memo.Entry] {
        let said = memo.lines.map(\.text)
        return memo.log.filter { entry in !said.contains { entry.text.hasSuffix($0) } }.suffix(5)
    }

    private var facts: some View {
        DeskRows {
            if let project = memo.project { DeskFact(sayOne("프로젝트"), project) }
            if memo.state == .applied { DeskFact(say("적용함"), memo.isMine ? say("직접 하기로 했어요") : say("맡겼어요")) }
            if memo.state != .applied, let day = memo.reminder?.day(in: plop) {
                DeskFact(say("알림")) {
                    Text(day)
                    DeskPill(say("취소")) { plop.press(memo: memo.id, .unremind) }
                }
            }
            if let url = memo.url { DeskSource(url: url, name: memo.source) }
        }
    }

    private var thought: some View {
        DeskRows(say("plop 의 생각")) {
            if memo.state == .reading {
                HStack(spacing: 10) {
                    PlopDesign.Mark.running
                    Text(say("읽고 있어요"))
                }
                .padding(.horizontal, 16)
                .frame(maxWidth: .infinity, minHeight: 46, alignment: .leading)
            } else {
                if memo.state == .out, let ask = memo.question { DeskTell(ask) }
                if let gist = memo.gist ?? memo.line { DeskTell(gist) }
                if let place = memo.place { DeskTell(say("쓸 곳"), place) }
                if let cost = memo.cost { DeskTell(say("드는 품"), cost) }
                if let block = memo.block { DeskTell(say("걸리는 것"), block) }
                if let step = memo.step { DeskTell(say("해 본다면"), step) }
            }
        }
    }

    private var ideas: some View {
        DeskRows(say("다른 곳에 쓴다면")) {
            ForEach(memo.ideas) { idea in
                HStack(spacing: 12) {
                    Group { if let place = idea.place { DeskTell(place, idea.text) } else { DeskTell(idea.text) } }.help(idea.why ?? "")
                    if memo.state != .reading {
                        DeskPill(say("이걸로")) { plop.tell(memo: API.apply(memo: memo.id, words: idea.text, place: idea.place), saying: say("맡겼어요")) }
                            .accessibilityLabel(say("“\(idea.text)” 해 보기"))
                            .padding(.trailing, 12)
                    }
                }
            }
        }
    }
}

/// 메모에 대해 주고받은 말.
private struct MemoDeskTalk: View {
    let memo: Memo

    var body: some View {
        if !memo.lines.isEmpty || memo.isAnswering {
            VStack(alignment: .leading, spacing: 12) {
                Text(say("덧붙인 말")).type(12, .medium).foregroundStyle(Tone.muted).padding(.leading, 2).accessibilityAddTraits(.isHeader)
                ForEach(memo.lines) { line in
                    if line.isMine { mine(line.text) } else { Text(line.text).lineSpacing(6).textSelection(.enabled).fixedSize(horizontal: false, vertical: true).padding(.leading, 2) }
                }
                if memo.isAnswering {
                    HStack(spacing: 9) {
                        PlopDesign.Mark.running
                        Text(memo.isStuck ? say("곧 다시 볼게요") : say("다시 보고 있어요")).foregroundStyle(Tone.muted)
                    }
                    .padding(.leading, 2)
                }
            }
            .padding(.top, 28)
        }
    }

    private func mine(_ words: String) -> some View {
        Text(words).lineSpacing(5).textSelection(.enabled)
            .padding(.horizontal, 15)
            .padding(.vertical, 10)
            .background(Tone.fill, in: UnevenRoundedRectangle(topLeadingRadius: 18, bottomLeadingRadius: 18, bottomTrailingRadius: 5, topTrailingRadius: 18, style: .continuous))
            .frame(maxWidth: 480, alignment: .trailing)
            .frame(maxWidth: .infinity, alignment: .trailing)
    }
}

/// 이름과 적은 말을 고친다. 글이 바뀌면 plop 이 처음부터 다시 읽어서, 치는 동안에는 보내지 않는다.
private struct MemoDeskEdit: View {
    let memo: Memo
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var title = ""
    @State private var text = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        DeskDoc(say("메모 고치기")) {
            EmptyView()
        } main: {
            VStack(alignment: .leading, spacing: 12) {
                TextField(say("제목"), text: $title).textFieldStyle(.plain).type(16, .semibold).foregroundStyle(Tone.strong).focused($isTyping)
                Rectangle().fill(Tone.line).frame(height: 1)
                TextField(memo.url == nil ? say("메모") : say("함께 적은 말"), text: $text, axis: .vertical)
                    .textFieldStyle(.plain).lineSpacing(6).lineLimit(5...20)
                HStack(spacing: 6) {
                    Spacer()
                    DeskPill(say("취소"), action: done).keyboardShortcut(.cancelAction)
                    DeskPill(say("저장"), isMain: true, action: save).disabled(title.allSatisfy(\.isWhitespace)).keyboardShortcut(.return, modifiers: .command)
                }
            }
            .padding(EdgeInsets(top: 15, leading: 16, bottom: 10, trailing: 16))
            .deskField()
        }
        .onAppear { (title, text, isTyping) = (memo.title, saved, true) }
    }

    private var saved: String { memo.said ?? memo.note ?? "" }

    private func save() {
        let name = title.trimmingCharacters(in: .whitespacesAndNewlines), words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if name != memo.title { plop.rename(memo: memo.id, name) }
        if !words.isEmpty, words != saved { plop.write(memo: memo.id, words) }
        if name != memo.title || !words.isEmpty && words != saved { plop.remark(say("고쳤어요")) }
        done()
    }
}

/// Mac 에서 plop 이 찾아 온 것 한 장.
struct TipDesk: View {
    let id: Int
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    init(_ id: Int) { self.id = id }

    var body: some View {
        let page = plop.memos.tips.value
        let all = (page?.fresh ?? []) + (page?.kept ?? []) + (page?.hidden ?? [])
        Group {
            if let tip = all.first(where: { $0.id == id }) {
                DeskDoc(tip.title) {
                    if page?.hidden.contains(where: { $0.id == id }) == true {
                        DeskPill(say("되돌리기"), isMain: true) { plop.unhide(tip: tip) }
                    } else if page?.fresh.contains(where: { $0.id == id }) == true {
                        DeskPill(say("관심 없음")) { plop.hide(tip: tip) }
                        DeskPill(say("담기"), isMain: true) { plop.keep(tip: tip) }
                    }
                } main: {
                    DeskRows { if let url = tip.url { DeskSource(url: url, name: tip.source) { plop.press(tip: id, .open) } } }
                    thought(tip)
                }
            } else {
                DeskBlank(page == nil ? "" : say("지나간 제안이에요"))
            }
        }
        .task { await plop.memos.tips.watch() }
    }

    private func thought(_ tip: Tip) -> some View {
        DeskRows(say("plop 의 생각")) {
            if let why = tip.why { DeskTell(why) }
            if let topic = tip.topic { DeskTell(say("쓸 곳"), topic) }
            if let step = tip.step {
                HStack(spacing: 12) {
                    DeskTell(say("해 본다면"), step)
                    if let job = tip.applied?.jobs.first {
                        DeskPill(say("보기")) { go(.job(job)) }.padding(.trailing, 12)
                    } else {
                        DeskPill(say("해 보기")) { plop.apply(tip: id) }.padding(.trailing, 12)
                    }
                }
            }
        }
    }
}
#endif
