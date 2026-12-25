import SwiftUI

/// 아이폰의 아래 찾기 칸. 손이 닿는 자리에 유리 알약 하나로 떠 있고, 목록은 그 밑으로 지나간다.
/// `.bottomBar { FindBar($word, "스레드 찾기") }`
public struct FindBar: View {
    private let hint: String
    private let done: () -> Void
    @Binding private var text: String
    @Binding private var focus: Bool
    @FocusState private var typing: Bool
    @Environment(\.barStand) private var stand

    /// focus 로 바깥에서 초점을 옮긴다.
    public init(_ text: Binding<String>, _ hint: String, focus: Binding<Bool>? = nil, done: @escaping () -> Void = {}) {
        _text = text
        self.hint = hint
        _focus = focus ?? .constant(false)
        self.done = done
    }

    public var body: some View {
        HStack(spacing: 10) {
            Glyph(.search, 16, .medium).foregroundStyle(Tone.muted)
            TextField(text: $text, prompt: Text(hint).foregroundStyle(Tone.hint)) { Text(hint) }
                .textFieldStyle(.plain)
                .type(.body)
                .foregroundStyle(Tone.strong)
                .submitLabel(.search)
                .autocorrectionDisabled()
                .focused($typing)
                .onSubmit(done)
            if !text.isEmpty { ClearButton($text) }
        }
        .padding(.leading, 18)
        .padding(.trailing, 14)
        .frame(minHeight: 46)
        .contentShape(Capsule())
        .onTapGesture { typing = true }
        .glass(Capsule())
        .keepsKeys()
        .padding(.horizontal, Extent.barSide)
        .padding(.top, 14)
        .padding(.bottom, 12)
        .onChange(of: focus) { if focus != typing { typing = focus } }
        .onChange(of: typing) { if focus != typing { focus = typing } }
        .onChange(of: stand?.isAsked) {
            guard let stand, stand.isAsked else { return }
            (stand.isAsked, typing) = (false, true)
        }
    }
}
