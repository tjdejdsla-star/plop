import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 말풍선을 잡는 손: 길게 누르기, 오른쪽 단추, Mac 에서 올려 두면 옆에 나오는 단추. 셋 다 같은 메뉴를 연다.
struct BubbleHold<Content: View>: View {
    let said: Item.Said
    let id: String
    let chat: OpenChat
    let plop: Plop
    /// 단추가 나오는 쪽.
    let side: HorizontalEdge
    /// 참이면 글을 골라서 복사하는 중이다.
    @ViewBuilder let content: (Bool) -> Content
    @State private var isPicking = false
    @State private var isOver = false
    @State private var isOpen = false
    @State private var isMoving = false
    @Environment(\.go) private var go

    var body: some View {
        #if os(macOS)
        HStack(alignment: .top, spacing: 4) {
            if side == .leading { handle }
            bubble
            if side == .trailing { handle }
        }
        .contentShape(Rectangle())
        .onHover { isOver = $0 }
        #else
        bubble
        #endif
    }

    @ViewBuilder private var bubble: some View {
        if isPicking {
            VStack(alignment: side == .leading ? .trailing : .leading, spacing: 4) {
                content(true)
                Button { isPicking = false } label: { TailNote(say("고르기 끝내기"), .close) }.buttonStyle(.plain)
            }
        } else if !isMac, !Novel.menus.isIn {
            // 아이폰의 스레드에서는 말풍선의 글을 그 자리에서 고른다
            content(false).textSelection(.enabled)
        } else {
            content(false)
                .heldShape()
                .heldMenu(note: note) { groups }
                .popup($isMoving) {
                    ThreadPick(but: chat.id) { thread in
                        if let talk = said.id { hand.move(talk, to: thread) } else { hand.send(said.text, to: thread) }
                    } close: { isMoving = false }
                }
        }
    }

    private var hand: BubbleHand { BubbleHand(plop: plop, chat: chat, go: go) }

    /// 정확한 시각과 답한 AI. 늘 보일 것은 아니라 메뉴에만 적는다.
    private var note: String? {
        guard Novel.menus.isIn else { return nil }
        return [said.at.map { "\(Moment.day($0)) \(Moment.time($0))" }, said.worker?.line].compactMap(\.self).joined(separator: " · ").line
    }

    private var groups: [[MenuItem]] {
        let words = [
            MenuItem(say("텍스트 선택"), .cursor) { isPicking = true },
            MenuItem(say("복사"), .copy) { BubbleHand.copy(said.text, plop) },
            MenuItem(say("답장"), .answer) { hand.cite(said.text) },
        ]
        guard Novel.menus.isIn else { return [words] }
        return [words, [MenuItem(say("메모로 담기"), .memo) { hand.memo(said.text) }] + (said.isMine ? mine : theirs)]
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
        guard let talk = said.id else { return [MenuItem(say("다른 스레드로 보내기"), .move) { isMoving = true }] }
        return [
            MenuItem(say("다른 스레드로 옮기기"), .move) { isMoving = true },
            MenuItem(say("새 스레드로 옮기기"), .write) { hand.move(talk, to: nil) },
        ]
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
            if isOver || isOpen {
                GlassButton(.dots, say("이 말로 할 일"), size: .small) { isOpen.toggle() }
                    .popup($isOpen) {
                        VStack(alignment: .leading, spacing: 0) {
                            if let note { Text(note).type(.sub).foregroundStyle(Tone.faint).padding(.horizontal, 16).padding(.top, 10) }
                            MenuList(groups)
                        }
                    }
                    .transition(.opacity)
            }
        }
        .frame(width: 28, height: 28)
        .padding(.top, 5)
        .animation(Move.small, value: isOver)
    }
    #endif
}

extension View {
    /// 길게 누를 때 떠오르는 모양.
    @ViewBuilder func heldShape() -> some View {
        #if os(iOS)
        contentShape(.contextMenuPreview, .bubble)
        #else
        self
        #endif
    }
}

private extension String {
    var line: String? { isEmpty ? nil : self }
}

/// 말풍선 메뉴가 하는 일.
struct BubbleHand {
    let plop: Plop
    let chat: OpenChat
    let go: Go

    private var pen: Pen { plop.pens[.thread(chat.id)] }

    static func copy(_ text: String, _ plop: Plop) {
        #if os(macOS)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        #else
        UIPasteboard.general.string = text
        #endif
        plop.remark(say("복사했어요"))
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

/// 어느 스레드로. 이름으로 찾는다.
struct ThreadPick: View {
    let but: Int
    let pick: (Int) -> Void
    let close: () -> Void
    @State private var words = ""
    @State private var rows: [Bench] = []
    @Environment(Plop.self) private var plop

    init(but: Int, pick: @escaping (Int) -> Void, close: @escaping () -> Void) {
        self.but = but
        self.pick = pick
        self.close = close
    }

    var body: some View {
        Panel {
            Field($words, say("스레드 찾기"), .search).padding(.horizontal, 4).padding(.bottom, 6)
            ForEach(rows) { row in
                PanelRow(row.title, sub: row.project) {
                    close()
                    pick(row.id)
                }
            }
            if rows.isEmpty { Hint(say("맞는 스레드가 없어요")).padding(10) }
        }
        .frame(maxHeight: 380)
        .onChange(of: words, initial: true) { look() }
        .task {
            await plop.threads.bench.watch()
        }
        .onChange(of: plop.threads.bench.value?.count) { look() }
    }

    private func look() {
        let all = (plop.threads.bench.value ?? []).filter { $0.id != but }
        let found = words.isEmpty ? all : all.filter { $0.title.localizedStandardContains(words) || ($0.project ?? "").localizedStandardContains(words) }
        rows = Array(found.prefix(12))
    }
}
