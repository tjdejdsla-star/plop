import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 확인할 것 하나: 그 자리에서 고치는 제목, 메모, 나온 곳. 아래의 단추로 끝낸다.
struct TodoView: View {
    private let id: Int
    /// 끝내거나 지워 목록에서 빠진 뒤에도 화면이 닫히는 동안 글이 남아 있게.
    @State private var last: Todo?
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave

    init(_ id: Int) { self.id = id }

    var body: some View {
        let now = plop.work.todos.first { $0.id == id }
        Leaf(now?.title ?? last?.title ?? say("확인할 것"), .own, width: Extent.reading) {
            if let todo = now ?? last {
                Column(width: Extent.reading) { TodoBody(todo: todo) }.bottomBar { foot(todo) }
            } else {
                Blank(say("이 확인할 것은 이제 없어요"), .check).frame(maxHeight: .infinity, alignment: .top)
            }
        } tail: {
            if let now, !now.isDone {
                BarMenu(.dots, say("더 보기"), isBare: true) {
                    [[MenuItem(say("지우기"), .trash) { finish(now) { plop.drop(now) } }]]
                }
            }
        }
        .onChange(of: now, initial: true) { if let now { last = now } }
    }

    private func foot(_ todo: Todo) -> some View {
        GlassButton(todo.isDone ? say("다시 확인할 것으로") : say("끝냄"), nil, .main, size: .mid, wide: true) {
            finish(todo) { plop.check(todo, done: !todo.isDone) }
        }
        .frame(maxWidth: Extent.reading)
        .padding(.horizontal, Space.side)
        .padding(.bottom, Space.medium)
    }

    private func finish(_ todo: Todo, _ act: () -> Void) {
        last = todo
        act()
        leave?()
    }
}

private struct TodoBody: View {
    let todo: Todo
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var thread: Chat?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(todo.isDone ? say("끝낸 확인") : say("확인할 것")).type(.sub).foregroundStyle(Tone.faint)
            TodoTitle(todo: todo).padding(.top, 6)
            if let note = todo.note {
                cap(say("메모"))
                Text(note).type(.body).foregroundStyle(Tone.muted).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
            if let thread {
                cap(say("나온 곳"))
                Button { go(.thread(thread.id)) } label: { place(say("‘\(thread.title)’ 스레드")) }
                    .buttonStyle(DimStyle())
                    .accessibilityHint(say("그 스레드로 가요"))
            } else if let from = todo.from {
                cap(say("나온 곳"))
                Text(from).type(.value).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: todo.job) { if let job = todo.job { thread = await plop.threads.holding(job: job) } }
    }

    private func cap(_ name: String) -> some View {
        Text(name).type(pick(12, 13), .semibold).foregroundStyle(Tone.faint).padding(.top, 28).padding(.bottom, 8)
    }

    private func place(_ name: String) -> some View {
        HStack(spacing: 8) {
            Text(name).type(.value).foregroundStyle(Tone.strong).lineLimit(2).multilineTextAlignment(.leading)
            Spacer(minLength: 8)
            Glyph(.next, 13, .semibold).foregroundStyle(Tone.trace)
        }
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

/// 누르면 바로 고쳐지는 제목. 줄을 바꾸거나 다른 곳을 누르면 저장한다.
private struct TodoTitle: View {
    let todo: Todo
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        TextField(say("확인할 것"), text: $text, axis: .vertical)
            .type(pick(.title, .big))
            .foregroundStyle(Tone.strong)
            .lineLimit(1...4)
            .textFieldStyle(.plain)
            .focused($isTyping)
            .submitLabel(.done)
            .disabled(todo.isDone)
            .accessibilityLabel(say("확인할 것의 제목"))
            .onChange(of: todo.title, initial: true) { if !isTyping { text = todo.title } }
            .onChange(of: text) {
                guard text.contains("\n") else { return }
                text = text.replacing("\n", with: "")
                isTyping = false
            }
            .onChange(of: isTyping) { if !isTyping { save() } }
    }

    private func save() {
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !said.isEmpty, said != todo.title else { return text = todo.title }
        plop.rename(todo, said)
    }
}
