import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

extension LineNote {
    /// 이 메모가 붙은 줄인가. 더한 줄과 뺀 줄은 번호가 같을 수 있어 글까지 본다.
    func sits(on row: Patch.Line, in file: Patch.File) -> Bool {
        guard path == file.path, line == row.new ?? row.old else { return false }
        guard let first = quote?.split(separator: "\n", omittingEmptySubsequences: false).first else { return row.text.isEmpty || quote == nil }
        return first == row.text[...] || first.trimmingCharacters(in: .whitespaces) == row.text.trimmingCharacters(in: .whitespaces)
    }
}

/// 고른 줄 바로 아래의 쓰는 칸. 다른 줄을 이어서 누르면 거기까지 고른 것이 된다.
struct NoteEditor: View {
    let job: Int
    let choice: PlopText.Changes.Choice
    let close: () -> Void
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @State private var typing = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Text(place).type(.tag).foregroundStyle(Tone.faint)
            Editor($text, say("여기를 어떻게 고칠까요?"), lines: 1...5, step: .row, focus: $typing, send: save)
                .padding(10)
                .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
            HStack(spacing: Space.large) {
                Spacer(minLength: 0)
                WordButton(say("취소"), step: .sub, action: close)
                GlassButton(say("메모 남기기"), nil, .main, size: .small, action: save).disabled(isEmpty)
            }
        }
        .noteBox()
        .inSight()
        .onAppear { typing = true }
    }

    private var isEmpty: Bool { text.allSatisfy(\.isWhitespace) }
    private var place: String {
        let from = min(choice.from, choice.to), to = max(choice.from, choice.to)
        return from == to ? say("\(from)번째 줄") : say("\(from)~\(to)번째 줄")
    }

    private func save() {
        guard !isEmpty else { return }
        let quote = choice.lines.map(\.text).joined(separator: "\n")
        plop.note(job: job, path: choice.file.path, line: choice.from, quote: quote.isEmpty ? nil : String(quote.prefix(600)), text.trimmingCharacters(in: .whitespacesAndNewlines))
        close()
    }
}

/// 줄 아래에 남아 있는 메모. 보내기 전에는 고치고 지울 수 있다.
struct NoteRow: View {
    let job: Int
    let note: LineNote
    @Environment(Plop.self) private var plop
    @State private var text: String?
    @State private var typing = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            if let now = text {
                Editor(Binding { now } set: { text = $0 }, say("여기를 어떻게 고칠까요?"), lines: 1...5, step: .row, focus: $typing, send: save)
                    .padding(10)
                    .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
                HStack(spacing: Space.large) {
                    Spacer(minLength: 0)
                    WordButton(say("취소"), step: .sub) { text = nil }
                    GlassButton(say("고치기"), nil, .main, size: .small, action: save)
                }
            } else {
                HStack(alignment: .firstTextBaseline, spacing: Space.large) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(note.text).type(.row).foregroundStyle(Tone.strong).frame(maxWidth: .infinity, alignment: .leading)
                        if let state { Text(state).type(.tag).foregroundStyle(Tone.faint) }
                    }
                    if note.state == .open {
                        WordButton(say("고치기"), step: .sub) { text = note.text; typing = true }
                        WordButton(say("지우기"), step: .sub) { plop.drop(job: job, note: note) }
                    }
                }
            }
        }
        .noteBox()
        .inSight(text != nil)
    }

    private var state: String? {
        switch note.state {
        case .open: nil
        case .sent: say("고치는 중이에요")
        case .done: say("반영했어요")
        }
    }

    private func save() {
        let new = (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if !new.isEmpty, new != note.text { plop.change(job: job, note: note, new) }
        text = nil
    }
}

private extension View {
    /// 코드와 갈라 보이게 하는 상자.
    func noteBox() -> some View {
        padding(12)
            .frame(maxWidth: Extent.reading, alignment: .leading)
            .background(Tone.card, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
            .overlay { RoundedRectangle(cornerRadius: Round.medium, style: .continuous).strokeBorder(Tone.line) }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
    }
}

/// 메모가 모이면 아래에 뜨는 막대. 한 번에 보낸다.
struct NotesBar: View {
    let job: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        let count = (plop.work.notes(job: job).value ?? []).count { $0.state == .open }
        if count > 0 {
            HStack(spacing: Space.medium) {
                Text(say("메모 \(count)개")).type(.row, .medium).foregroundStyle(Tone.text)
                Spacer(minLength: 0)
                GlassButton(say("고쳐 달라고 보내기"), .send, .main) { if Press.take() { plop.sendNotes(job: job) } }
            }
            .frame(maxWidth: Extent.reading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, Space.small)
            .transition(.opacity)
        }
    }
}
