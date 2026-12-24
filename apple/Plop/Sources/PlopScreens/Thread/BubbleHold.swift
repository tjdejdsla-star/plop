import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 말풍선을 잡는 손. 아이폰은 길게 누르고, Mac 은 오른쪽 단추나 손을 올리면 옆에 나오는 단추로 같은 메뉴를 연다.
struct BubbleHold<Content: View>: View {
    let said: Item.Said
    let id: String
    let chat: OpenChat
    let plop: Plop
    /// 단추가 나오는 쪽.
    let side: HorizontalEdge
    @ViewBuilder let content: Content
    @State private var isOver = false
    @State private var isMoving = false
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud

    var body: some View {
        #if os(macOS)
        HStack(alignment: .top, spacing: 4) {
            if side == .leading { handle }
            held
            if side == .trailing { handle }
        }
        .contentShape(Rectangle())
        .onHover { isOver = $0 }
        #else
        held
        #endif
    }

    private var held: some View {
        content
            .bubbleMenu(words, isMine: said.isMine, note: note) { groups }
            .modifier(PickWindow(isOpen: $isMoving) { ThreadPick(but: chat.id) { move(to: $0) } close: { isMoving = false } })
    }

    /// 베끼고 답장할 글. 답은 마크다운 기호를 뺀 글이다.
    private var words: String { said.isMine ? said.text : Writing(said.text).plain }
    private var hand: BubbleHand { BubbleHand(plop: plop, chat: chat, go: go) }

    private func move(to thread: Int) { if let talk = said.id { hand.move(talk, to: thread) } else { hand.send(said.text, to: thread) } }

    /// 정확한 시각과 답한 AI. 늘 보일 것은 아니라 메뉴에만 적는다.
    private var note: String? {
        [said.at.map { "\(Moment.day($0)) \(Moment.time($0))" }, said.worker?.line].compactMap(\.self).joined(separator: " · ").line
    }

    private var groups: [[MenuItem]] {
        [BubbleHand.words(words, plop, go, thud) { hand.cite(words) }, [MenuItem(say("메모로 담기"), .memo) { hand.memo(said.text) }] + (said.isMine ? mine : theirs)]
    }

    private var mine: [MenuItem] {
        [
            MenuItem(say("고쳐서 다시"), .rename) { hand.edit(said) },
            MenuItem(say("여기로 되돌리기"), .undo, again: say("이 말부터 뒤의 것은 보관함으로 옮겨 둬요")) { hand.back(to: said) },
            MenuItem(say("여기서 갈라 보기"), .steps) { hand.branch(before: id, said.text) },
        ] + away
    }

    /// 말을 옮기면 그 답과 거기서 나온 일도 함께 간다. 일에만 적힌 말은 옮길 수 없어서 글만 그 스레드의 쓰는 칸에 넣는다.
    private var away: [MenuItem] {
        let near = (plop.threads.bench.value ?? []).filter { $0.id != chat.id }.prefix(8).map { row in MenuItem(row.title, sub: row.project) { move(to: row.id) } }
        let find = [MenuItem(say("다른 스레드 찾기"), .search) { isMoving = true }]
        guard let talk = said.id else { return [MenuItem(say("다른 스레드로 보내기"), .move, under: [near, find])] }
        let new = [MenuItem(say("새 스레드로"), .write) { hand.move(talk, to: nil) }]
        return [MenuItem(say("다른 스레드로 옮기기"), .move, under: [new, near, find])]
    }

    private var theirs: [MenuItem] {
        var out: [MenuItem] = []
        if said.isDone, let asked = chat.asked(before: id) { out.append(MenuItem(say("다시 답하기"), .retry) { hand.again(asked) }) }
        if let next = chat.asked(after: id) {
            out.append(MenuItem(say("여기로 되돌리기"), .undo, again: say("이 답 뒤의 것은 보관함으로 옮겨 둬요")) { hand.back(to: next) })
        }
        out.append(MenuItem(say("여기서 갈라 보기"), .steps) { hand.branch(at: id) })
        return out + away
    }

    #if os(macOS)
    private var handle: some View {
        ZStack {
            if isOver {
                DeskMenu(.dots, say("이 말로 할 일"), size: 13, side: 26) { groups }.fixedSize().transition(.opacity)
            }
        }
        .frame(width: 28, height: 28)
        .padding(.top, 5)
        .animation(Move.small, value: isOver)
    }
    #endif
}

extension View {
    /// 말풍선을 길게 누르거나 오른쪽으로 누르면 뜨는 메뉴. 아이폰에서는 긴 말도 열네 줄까지만 들어 올려 보인다.
    /// Mac 에서는 글을 바로 끌어서 고른다.
    @ViewBuilder func bubbleMenu(
        _ text: @autoclosure @escaping () -> String, isMine: Bool, note: String?, isUp: @escaping (Bool) -> Void = { _ in }, _ groups: @escaping () -> [[MenuItem]]
    ) -> some View {
        #if os(iOS)
        contentShape(.contextMenuPreview, .bubble).contextMenu {
            if let note {
                Text(note)
                Divider()
            }
            MenuLines(groups())
        } preview: {
            BubblePeek(text: text, isMine: isMine).onAppear { isUp(true) }.onDisappear { isUp(false) }
        }
        #else
        textSelection(.enabled).heldMenu(note: note, groups)
        #endif
    }
}

#if os(iOS)
/// 메뉴 위에 들어 올린 말풍선. 물은 떠 있는 그림으로 옮기지 못해 같은 꼴의 판으로 보인다.
private struct BubblePeek: View {
    /// 메뉴가 열릴 때 읽는다. 줄마다 미리 읽어 두면 굴릴 때 무겁다.
    let text: () -> String
    let isMine: Bool

    var body: some View {
        Text(text()).type(.body).foregroundStyle(Tone.strong).lineLimit(14).multilineTextAlignment(.leading)
            // 너비를 먼저 정해야 높이가 맞게 잡힌다. 최대 너비만 주면 한 줄 길이로 재어 위가 잘린다
            .frame(width: Self.width, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 18)
            .padding(.vertical, 13)
            .background(isMine ? Tone.fill : Tone.page)
    }

    private static var width: CGFloat {
        let screen = UIApplication.shared.connectedScenes.lazy.compactMap { ($0 as? UIWindowScene)?.screen.bounds.width }.first ?? 393
        return min(320, screen - 72)
    }
}
#endif

private extension String {
    var line: String? { isEmpty ? nil : self }
}

/// 말풍선 메뉴가 하는 일.
struct BubbleHand {
    let plop: Plop
    let chat: OpenChat
    let go: Go

    private var pen: Pen { plop.pens[.thread(chat.id)] }

    /// 어느 말풍선에나 있는 셋. Mac 은 글을 바로 끌어 고를 수 있어 앞의 것이 없다.
    static func words(_ text: @autoclosure @escaping () -> String, _ plop: Plop, _ go: Go, _ thud: Thud, cite: @escaping () -> Void) -> [MenuItem] {
        (isMac ? [] : [MenuItem(say("텍스트 선택"), .cursor) { go(.words(text())) }])
            + [MenuItem(say("복사"), .copy) { thud(); copy(text(), plop) }, MenuItem(say("답장"), .answer) { thud(); cite() }]
    }

    static func copy(_ text: String, _ plop: Plop, saying words: String = say("복사했어요")) {
        #if os(macOS)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        #else
        UIPasteboard.general.string = text
        #endif
        plop.remark(words)
    }

    func cite(_ text: String) {
        pen.cite(text)
        pen.isTyping = true
    }

    func memo(_ text: String) {
        Task { if await plop.add(memo: text) != nil { plop.remark(say("메모에 담았어요")) } }
    }

    /// 그 말을 거두어 쓰는 칸에 도로 넣는다. 고쳐서 보내면 거기서부터 다시 한다.
    func edit(_ said: Item.Said) {
        Task {
            guard await plop.rewind(thread: chat.id, to: said) != nil else { return }
            pen.text = said.text
            pen.cited = said.quote
            pen.isTyping = true
        }
    }

    func back(to said: Item.Said) { Task { _ = await plop.rewind(thread: chat.id, to: said) } }

    /// 앞의 말을 거두고 같은 말을 다시 보낸다.
    func again(_ asked: Item.Said) {
        Task {
            guard await plop.rewind(thread: chat.id, to: asked) != nil else { return }
            var line = Line(asked.quote.map { "> \($0)\n\n\(asked.text)" } ?? asked.text)
            line.thread = chat.id
            plop.send(line)
        }
    }

    /// 그 말을 하기 전까지를 들고 새 스레드로. 말은 쓰는 칸에 넣어 두어 고쳐 보낼 수 있다.
    func branch(before id: String, _ words: String) { branch(chat.job(before: id), words) }
    func branch(at id: String) { branch(chat.job(at: id), "") }

    private func branch(_ job: Int?, _ words: String) {
        pen.branch = Branching(after: job)
        if pen.text.isEmpty { pen.text = words }
        pen.isTyping = true
    }

    /// 말과 답, 거기서 나온 일을 옮기고 따라간다. `thread` 가 nil 이면 새 스레드로.
    func move(_ talk: Int, to thread: Int?) {
        Task { if let new = await plop.move(talk: talk, from: chat.id, to: thread) { go(.thread(new)) } }
    }

    /// 그 스레드의 쓰는 칸에 넣고 연다. 보낼지는 거기서 정한다.
    func send(_ text: String, to thread: Int) {
        plop.pens[.thread(thread)].put(text)
        go(.thread(thread))
    }
}

/// 찾아서 고르는 창. Mac 은 누른 자리에 붙고, 아이폰은 아래에서 올라온다.
struct PickWindow<Inside: View>: ViewModifier {
    @Binding var isOpen: Bool
    @ViewBuilder let inside: () -> Inside

    func body(content: Content) -> some View {
        #if os(macOS)
        content.popover(isPresented: $isOpen, arrowEdge: .bottom) { inside().frame(width: 340, height: 380) }
        #else
        content.sheet(isPresented: $isOpen) {
            inside().padding(.top, 12).presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Tone.page)
        }
        #endif
    }
}

/// 어느 스레드로. 이름으로 찾는다.
struct ThreadPick: View {
    let but: Int
    let pick: (Int) -> Void
    let close: () -> Void
    @State private var words = ""
    @State private var rows: [Bench] = []
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(spacing: 0) {
            Field($words, say("스레드 찾기"), .search).padding(12)
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(rows) { row in
                        Row(row.title, sub: row.project) {
                            close()
                            pick(row.id)
                        }
                    }
                    if rows.isEmpty { Hint(say("맞는 스레드가 없어요")).padding(.vertical, 10) }
                }
                .padding(.horizontal, 12)
                .padding(.bottom, 12)
            }
        }
        .onChange(of: words, initial: true) { look() }
        .task { await plop.threads.bench.watch() }
        .onChange(of: plop.threads.bench.value?.count) { look() }
    }

    private func look() {
        let all = (plop.threads.bench.value ?? []).filter { $0.id != but }
        let found = words.isEmpty ? all : all.filter { $0.title.localizedStandardContains(words) || ($0.project ?? "").localizedStandardContains(words) }
        rows = Array(found.prefix(40))
    }
}
