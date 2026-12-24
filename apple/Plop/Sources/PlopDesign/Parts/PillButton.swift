import SwiftUI

/// 줄 안에서 그 줄에 답하는 단추. 아이폰에서는 옅은 알약이고 Mac 에서는 작은 유리 단추다.
/// `PillButton("아니요") { … }`, 으뜸이면 `PillButton("저장", isMain: true) { … }`
public struct PillButton: View {
    private let words: String
    private let isMain: Bool
    private let action: () -> Void
    @State private var taps = 0
    @Environment(\.isEnabled) private var isEnabled

    public init(_ words: String, isMain: Bool = false, action: @escaping () -> Void) {
        self.words = words
        self.isMain = isMain
        self.action = action
    }

    public var body: some View {
        #if os(macOS)
        GlassButton(words, nil, isMain ? .main : .plain, size: .small, action: action)
        #else
        Button {
            taps += 1
            action()
        } label: { face }
            .buttonStyle(PillPress())
            .opacity(isEnabled ? 1 : 0.35)
            .feel(taps)
            .fixedSize()
        #endif
    }

    /// 보이는 것보다 위아래로 2씩 더 눌린다. 줄의 높이는 그대로다.
    private var face: some View {
        Text(words).type(.value, .semibold, tight: true).lineLimit(1)
            .foregroundStyle(isMain ? Tone.inverse : Tone.strong)
            .padding(.horizontal, 16)
            .frame(minHeight: 40)
            .background(isMain ? Tone.strong : Tone.well, in: Capsule())
            .padding(.vertical, 2)
            .contentShape(Capsule())
            .padding(.vertical, -2)
    }
}

#if os(iOS)
private struct PillPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.scaleEffect(configuration.isPressed ? 0.94 : 1).animation(Move.small, value: configuration.isPressed)
    }
}
#endif
