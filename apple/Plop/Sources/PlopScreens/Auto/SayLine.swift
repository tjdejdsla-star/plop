import PlopDesign
import SwiftUI

/// 묶음 안에서 말로 시키는 한 줄: 적는 칸과 보내는 화살표.
struct SayLine: View {
    private let hint: String
    private let words: String
    private let isPill: Bool
    private let send: (String) async -> Bool
    @State private var text = ""
    @State private var isTyping = false
    @State private var isBusy = false

    /// `words` 는 화살표를 읽어 주는 말. `send` 가 참이면 칸을 비우고, 거짓이면 적은 말을 그대로 둔다.
    /// `isPill` 은 묶음 밖에 따로 놓는 유리 알약.
    init(_ hint: String, _ words: String, isPill: Bool = false, send: @escaping (String) async -> Bool) {
        self.hint = hint
        self.words = words
        self.isPill = isPill
        self.send = send
    }

    var body: some View {
        if isPill { pill } else { row }
    }

    private var pill: some View {
        HStack(alignment: .bottom, spacing: 8) {
            Editor($text, hint, lines: 1...4, step: .value, focus: $isTyping, send: go).disabled(isBusy).padding(.vertical, 11)
            Button(action: go) {
                Glyph(.send, 14, .bold).foregroundStyle(Tone.inverse)
                    .frame(width: 30, height: 30)
                    .glass(Circle(), tint: Tone.strong)
                    .frame(width: Extent.touch, height: Extent.touch)
                    .contentShape(Circle())
            }
            .buttonStyle(PressStyle())
            .disabled(said.isEmpty || isBusy)
            .opacity(said.isEmpty || isBusy ? 0.3 : 1)
            .accessibilityLabel(words)
        }
        .padding(.leading, 16)
        .padding(.trailing, 4)
        .glass(RoundedRectangle(cornerRadius: Extent.touch / 2, style: .continuous))
    }

    private var row: some View {
        HStack(alignment: .bottom, spacing: 10) {
            Editor($text, hint, lines: 1...4, size: TypeStep.body.size, focus: $isTyping, send: go).disabled(isBusy)
            Button(action: go) {
                Glyph(.sendRound, 26).foregroundStyle(said.isEmpty || isBusy ? Tone.faint : Tone.strong)
                    .opacity(said.isEmpty || isBusy ? 0.5 : 1)
                    .contentShape(Circle().inset(by: -7))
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
