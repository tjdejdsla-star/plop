import PlopDesign
import SwiftUI

/// 묶음 안에서 말로 시키는 한 줄: 적는 칸과 보내는 화살표.
struct SayLine: View {
    private let hint: String
    private let words: String
    private let send: (String) async -> Bool
    @State private var text = ""
    @State private var isTyping = false
    @State private var isBusy = false

    /// `words` 는 화살표를 읽어 주는 말. `send` 가 참이면 칸을 비우고, 거짓이면 적은 말을 그대로 둔다.
    init(_ hint: String, _ words: String, send: @escaping (String) async -> Bool) {
        self.hint = hint
        self.words = words
        self.send = send
    }

    var body: some View {
        HStack(alignment: .bottom, spacing: 10) {
            Editor($text, hint, lines: 1...4, focus: $isTyping, send: go).disabled(isBusy)
            Button(action: go) {
                Glyph(.send, 13, .bold).foregroundStyle(Tone.card)
                    .frame(width: 26, height: 26)
                    .background(said.isEmpty || isBusy ? Tone.faint : Tone.strong, in: Circle())
                    .contentShape(Circle().inset(by: -9))
            }
            .buttonStyle(DimStyle())
            .disabled(said.isEmpty || isBusy)
            .accessibilityLabel(words)
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, Space.medium)
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func go() {
        guard !said.isEmpty, !isBusy else { return }
        let words = said
        isBusy = true
        isTyping = false
        Task {
            if await send(words), text.trimmingCharacters(in: .whitespacesAndNewlines) == words { text = "" }
            isBusy = false
        }
    }
}
