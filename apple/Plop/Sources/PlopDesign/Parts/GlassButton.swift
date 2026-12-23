import SwiftUI

/// 유리 단추. 글이면 `GlassButton("보내기", .send, .main) { … }`, 그림만이면 `GlassButton(.back, "뒤로") { … }`
public struct GlassButton: View {
    /// main 은 한 화면에 하나, 오른쪽에 둔다.
    public enum Look: Sendable { case plain, main }
    public enum Size: Sendable { case small, regular, big }

    private let title: String?
    private let icon: Icon?
    private let words: String
    private let look: Look
    private let size: Size
    private let wide: Bool
    private let filled: Bool
    private let keys: String?
    private let action: () -> Void
    @State private var taps = 0
    @Environment(\.glassRoom) private var room

    /// 글 단추. wide 면 자리를 가득 채운다.
    public init(
        _ title: String, _ icon: Icon? = nil, _ look: Look = .plain, size: Size = .regular,
        wide: Bool = false, action: @escaping () -> Void
    ) {
        self.title = title
        self.icon = icon
        self.look = look
        self.size = size
        self.wide = wide
        self.action = action
        words = title
        filled = false
        keys = nil
    }

    /// 그림 단추. words 는 화면 읽기와 Mac 의 도움말에 쓰인다.
    public init(
        _ icon: Icon, _ words: String, _ look: Look = .plain, size: Size = .regular,
        filled: Bool = false, keys: String? = nil, action: @escaping () -> Void
    ) {
        self.icon = icon
        self.words = words
        self.look = look
        self.size = size
        self.filled = filled
        self.keys = keys
        self.action = action
        title = nil
        wide = false
    }

    public var body: some View {
        let button = Button {
            taps += 1
            action()
        } label: { face }
            .buttonStyle(GlassStyle(look: look, round: title == nil, filled: filled))
            .accessibilityLabel(words)
            .feel(taps)
        if title == nil { button.tip(words, keys) } else { button }
    }

    @ViewBuilder private var face: some View {
        if let title {
            HStack(spacing: size == .small ? 5 : 7) {
                if let icon { Glyph(icon, metric.icon, .semibold) }
                Text(title)
                    .type(metric.step, size == .small ? .medium : .semibold)
                    .multilineTextAlignment(.center)
                    .lineLimit(wide ? 2 : 1)
                    .minimumScaleFactor(0.8)
            }
            .padding(.horizontal, metric.side)
            .padding(.vertical, 4)
            .frame(maxWidth: wide ? .infinity : nil, minHeight: metric.height)
        } else if let icon {
            Glyph(icon, room == .panel ? metric.lone - 1.5 : metric.lone, look == .main ? .semibold : .medium, filled: filled)
                .frame(width: metric.height, height: metric.height)
        }
    }

    private var metric: (height: CGFloat, side: CGFloat, step: TypeStep, icon: CGFloat, lone: CGFloat) {
        switch size {
        case .small: pick((28, 11, .sub, 11, 13), (34, 14, .sub, 12, 14))
        case .regular: pick((32, 14, .row, 12, 15), (44, 18, .row, 14, 18))
        case .big: pick((40, 20, .row, 13, 17), (56, 24, .body, 15, 20))
        }
    }
}

private struct GlassStyle: ButtonStyle {
    let look: GlassButton.Look
    let round: Bool
    let filled: Bool

    func makeBody(configuration: Configuration) -> some View {
        GlassFace(style: self, pressed: configuration.isPressed, label: configuration.label)
    }
}

private struct GlassFace<Label: View>: View {
    let style: GlassStyle
    let pressed: Bool
    let label: Label
    @Environment(\.glassRoom) private var room
    @Environment(\.isEnabled) private var enabled
    @Environment(\.appearsActive) private var front
    @State private var over = false

    var body: some View {
        plate
            .contentShape(Capsule())
            .onHover { over = $0 }
            .animation(Move.small, value: over)
            .animation(Move.small, value: enabled)
    }

    @ViewBuilder private var plate: some View {
        let ink = label.foregroundStyle(tone)
        if style.look == .main, !enabled {
            ink.background(Tone.chosen, in: Capsule().inset(by: room == .open ? 0 : inner))
        } else if style.look == .main, room == .open, front {
            ink.glass(Capsule(), tint: Tone.strong, interactive: true)
        } else if style.look == .main {
            // Mac 의 뒤에 물러난 창에서는 유리가 색을 잃어 흰 글이 보이지 않는다. 그동안은 판으로 그린다
            ink.background(Tone.strong, in: Capsule().inset(by: room == .open ? 0 : inner)).opacity(pressed ? 0.7 : 1)
        } else if room == .open {
            ink.glass(Capsule(), interactive: enabled)
        } else {
            ink.background(lit ? Tone.chosen : room == .panel ? Tone.hover : .clear, in: Capsule().inset(by: inner))
        }
    }

    /// 유리 안의 동그라미는 닿는 자리보다 한 둘레 작다.
    private var inner: CGFloat { pick(room == .panel ? 1 : 3, 3) }
    private var lit: Bool { pressed || over || style.filled }

    private var tone: Color {
        if !enabled { return Tone.trace }
        if style.look == .main { return Tone.inverse }
        return !style.round || lit ? Tone.strong : pick(Tone.muted, Tone.strong)
    }
}
