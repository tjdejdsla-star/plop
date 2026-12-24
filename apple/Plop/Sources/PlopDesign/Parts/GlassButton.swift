import SwiftUI

/// 유리 단추. 글이면 `GlassButton("보내기", .send, .main) { … }`, 그림만이면 `GlassButton(.back, "뒤로") { … }`
public struct GlassButton: View {
    /// main 은 한 화면에 하나, 오른쪽에 둔다.
    public enum Look: Sendable { case plain, main }
    /// chip 은 글 옆에 붙는 한 둘레 낮은 것, answer 는 카드 위에서도 유리인 답 단추, tall 은 카드의 맨 아래에 나란히 서는 그것, mid 는 글이 많은 화면 가운데에 놓이는 큰 단추다.
    public enum Size: Sendable { case small, chip, regular, answer, tall, mid, big }

    private let title: String?
    private let icon: Icon?
    private let words: String
    private let look: Look
    private let size: Size
    private let wide: Bool
    private let number: String?
    private let filled: Bool
    private let keys: String?
    private let action: () -> Void
    @State private var taps = 0
    @Environment(\.glassRoom) private var room
    @Environment(\.rowRoom) private var row

    /// 글 단추. wide 면 자리를 가득 채운다. number 는 이름 뒤에 옅게 적는 글쇠.
    public init(
        _ title: String, _ icon: Icon? = nil, _ look: Look = .plain, size: Size = .regular,
        wide: Bool = false, number: String? = nil, action: @escaping () -> Void
    ) {
        self.title = title
        self.number = number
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
        number = nil
    }

    public var body: some View {
        let button = Button {
            taps += 1
            action()
        } label: { face }
            .buttonStyle(GlassStyle(look: look, round: title == nil, filled: filled, isInRow: isInRow, isFree: size == .answer || size == .tall))
            .accessibilityLabel(words)
            .feel(taps)
        if title == nil { button.tip(words, keys) } else { button }
    }

    @ViewBuilder private var face: some View {
        if let title {
            HStack(spacing: size == .small ? 5 : 7) {
                if let icon { Glyph(icon, metric.icon, .semibold) }
                Text(title)
                    .type(metric.step, size == .chip || size == .small && (isMac ? look == .plain : !isInRow) ? .medium : .semibold)
                    .multilineTextAlignment(.center)
                    .lineLimit(wide ? 2 : 1)
                    .minimumScaleFactor(0.8)
                if let number { Text(number).type(.tag, .medium).opacity(0.55).accessibilityHidden(true) }
            }
            .padding(.horizontal, metric.side)
            .padding(.vertical, 4)
            .frame(maxWidth: wide ? .infinity : nil, minHeight: metric.height)
        } else if let icon {
            Glyph(icon, lone.size, lone.weight, filled: filled).frame(width: lone.side, height: lone.side)
        }
    }

    /// 설정의 줄 안에 든 작은 단추. 줄이 높아지지 않게 한 둘레 낮다.
    private var isInRow: Bool { row == .card && size == .small }

    private var metric: (height: CGFloat, side: CGFloat, step: TypeStep, icon: CGFloat) {
        switch size {
        case .small: pick((28, isInRow ? 12 : 11, .sub, 11), isInRow ? (30, 12, .sub, 12) : (32, 14, .sub, 11))
        case .chip: pick((28, 11, .sub, 11), (30, 12, .sub, 12))
        case .regular where room == .card: pick((34, 14, .sub, 12), (40, 17, .plain, 13))
        case .regular: pick((32, 14, .pill, 12), (40, 16, .pill, 13))
        case .answer: (pick(32, 40), 18, .value, 13)
        case .tall: (pick(40, 50), 14, .value, 15)
        case .mid: pick((40, 20, .action, 13), (52, 14, .action, 15))
        case .big: pick((40, 20, .action, 13), (58, 24, .action, 15))
        }
    }

    /// 그림만 있는 단추의 너비와 그림. 작성칸 안에서는 바탕이 한 둘레 작아 그림도 조금 작다.
    private var lone: (side: CGFloat, size: CGFloat, weight: Font.Weight) {
        let inPanel = room == .panel
        let main = look == .main
        #if os(iOS)
        return switch size {
        case .small, .chip: (28, 12, .semibold)
        case .regular, .answer: (44, main ? 15 : inPanel ? 17 : 19, main ? .bold : .regular)
        case .tall, .mid, .big: (58, 20, main ? .semibold : .medium)
        }
        #else
        let side: CGFloat = switch size { case .small, .chip: 28; case .regular, .answer: 32; case .tall, .mid, .big: 40 }
        let glyph: CGFloat = switch size { case .small, .chip: 13; case .regular, .answer: 15; case .tall, .mid, .big: 17 }
        return inPanel ? (side, size == .small ? 14 : 16, main ? .semibold : size == .small ? .regular : .medium) : (side, glyph, main ? .semibold : .medium)
        #endif
    }
}

/// 그림 단추와 똑같이 생긴 그림. 시스템의 메뉴처럼 스스로 눌리는 것의 손잡이로 쓴다.
public struct GlassMark: View {
    private let icon: Icon
    @Environment(\.glassRoom) private var room
    @Environment(\.composerFold) private var fold

    public init(_ icon: Icon) { self.icon = icon }

    public var body: some View {
        let inPanel = !isMac && room == .panel
        let mark = Glyph(icon, pick(15, inPanel ? 17 : 19), pick(.medium, .regular))
            .foregroundStyle(inPanel ? Tone.muted : Tone.strong)
            .frame(width: pick(32, 44), height: pick(32, 44))
            .contentShape(Rectangle())
        if room == .open {
            mark.glass(Circle(), interactive: true)
        } else {
            mark.background(inPanel ? Tone.dip.opacity(1 - fold) : .clear, in: Circle().inset(by: 3 + 2 * fold))
        }
    }
}

public extension View {
    /// 안의 그림 단추를 유리 없이 그림만으로. 이름이 왼쪽에 붙는 머리의 오른쪽 단추가 그렇다.
    func bareButtons() -> some View { environment(\.glassRoom, .group) }
}

private struct GlassStyle: ButtonStyle {
    let look: GlassButton.Look
    let round: Bool
    let filled: Bool
    let isInRow: Bool
    let isFree: Bool

    func makeBody(configuration: Configuration) -> some View {
        GlassFace(style: self, pressed: configuration.isPressed, label: configuration.label)
    }
}

public extension EnvironmentValues {
    /// 이 화면 위에 설정이나 찾기가 떠 있다.
    @Entry var isBehind = false
}

private struct GlassFace<Label: View>: View {
    let style: GlassStyle
    let pressed: Bool
    let label: Label
    @Environment(\.glassRoom) private var around
    @Environment(\.composerFold) private var fold
    @Environment(\.isEnabled) private var able
    @Environment(\.isBehind) private var behind
    @Environment(\.appearsActive) private var front
    @State private var over = false
    /// 뒤로 물러나기 전에 누를 수 있었나.
    @State private var was: Bool?

    var body: some View {
        plate
            .reach()
            .onHover { over = $0 }
            .animation(Move.small, value: over)
            .animation(Move.small, value: enabled)
            .onChange(of: able, initial: true) { if !behind { was = able } }
    }

    /// 창 위에 다른 것이 떠서 못 누르는 동안에는 모습이 그대로다. 그동안 새로 생긴 단추는 누를 수 있는 것으로 보고,
    /// 빈 채로 시작하는 쓰는 칸의 것만 못 누르는 것으로 본다.
    private var enabled: Bool { behind ? was ?? (room != .panel) : able }

    private var room: GlassRoom { style.isFree ? .open : around }

    @ViewBuilder private var plate: some View {
        let ink = label.foregroundStyle(tone)
        if style.look == .main, !enabled, room == .panel {
            ink.background(Tone.strong, in: Capsule().inset(by: inner)).opacity(pick(0.2, 0.4))
        } else if style.look == .main, !enabled {
            ink.background(Tone.chosen, in: Capsule().inset(by: inner))
        } else if style.look == .main, room == .open, front {
            ink.glass(Capsule(), tint: Tone.strong, interactive: true)
        } else if style.look == .main {
            // Mac 의 뒤에 물러난 창에서는 유리가 색을 잃어 흰 글이 보이지 않는다. 그동안은 판으로 그린다
            ink.background(Tone.strong, in: Capsule().inset(by: inner)).opacity(pressed ? 0.7 : 1)
        } else if isMac, style.isInRow, !style.round {
            // Mac 의 설정 줄에서는 테두리만 있는 낮은 네모다
            let shape = RoundedRectangle(cornerRadius: 8, style: .continuous)
            ink.background(over && enabled ? Tone.hover : .clear, in: shape).overlay { shape.strokeBorder(Tone.deep, lineWidth: 1) }
                .opacity(pressed ? 0.6 : 1)
        } else if room == .open {
            ink.glass(Capsule(), interactive: enabled)
        } else if room == .card, !style.round {
            ink.background(isMac ? Tone.chosen.opacity(over ? 1.5 : 1) : Tone.deep, in: Capsule()).opacity(pressed ? 0.7 : 1)
        } else {
            ink.background(lit ? Tone.chosen : room == .panel && !isMac ? Tone.dip.opacity(1 - fold) : .clear, in: Capsule().inset(by: inner))
        }
    }

    /// 유리 안의 동그라미는 닿는 자리보다 한 둘레 작다.
    private var inner: CGFloat {
        switch room {
        case .open, .card: 0
        // 작성칸이 펴지면 동그라미가 조금 작아진다
        case .panel: pick(0, 3 + 2 * fold)
        case .group: 3
        }
    }
    private var lit: Bool { pressed || over || style.filled }

    private var tone: Color {
        if style.look == .main, enabled || room == .panel { return Tone.inverse }
        if !enabled { return Tone.trace }
        if isMac, style.isInRow, !style.round { return Tone.text }
        return !style.round || lit ? Tone.strong : room == .panel ? Tone.muted : pick(Tone.muted, Tone.strong)
    }
}

private extension View {
    /// 눌리는 자리. 아이폰의 낮은 단추는 보이는 것보다 위아래로 넓게 눌리되 줄의 높이는 늘리지 않는다.
    func reach() -> some View {
        #if os(iOS)
        padding(.vertical, 6).contentShape(Rectangle()).padding(.vertical, -6)
        #else
        contentShape(Capsule())
        #endif
    }
}
