import SwiftUI

public extension View {
    /// 유리 바탕. 투명도를 줄인 화면에서는 같은 모양의 판이 된다.
    func glass<S: InsettableShape>(_ shape: S, tint: Color? = nil, interactive: Bool = false) -> some View {
        modifier(GlassPlate(shape: shape, tint: tint, interactive: interactive))
    }
}

private struct GlassPlate<S: InsettableShape>: ViewModifier {
    let shape: S
    let tint: Color?
    let interactive: Bool
    @Environment(\.accessibilityReduceTransparency) private var solid

    func body(content: Content) -> some View {
        if solid {
            content
                .background(tint ?? Tone.card, in: shape)
                .overlay { shape.strokeBorder(Tone.edge, lineWidth: 1) }
        } else {
            content.glassEffect(.regular.tint(tint).interactive(interactive), in: shape)
        }
    }
}

/// 단추가 놓인 자리. 유리 위에 유리를 또 얹지 않으려고 안쪽 단추가 이것을 본다.
/// card 는 흰 카드 안. 카드의 단추는 유리 없이 회색과 먹색 알약이다.
enum GlassRoom { case open, group, panel, card }

extension EnvironmentValues {
    @Entry var glassRoom = GlassRoom.open
}

/// 그림 단추 여럿을 유리 한 덩어리로 묶는다. `GlassGroup { GlassButton(.search, "찾기") { … } … }`
public struct GlassGroup<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) { self.content = content() }

    public var body: some View {
        HStack(spacing: 0) { content }
            .environment(\.glassRoom, .group)
            .glass(Capsule())
    }
}

/// 여러 부품을 담는 유리 판. 작성칸이 이것이다. 안의 단추는 제 유리를 버리고 옅은 동그라미가 된다.
public struct GlassPanel<Content: View>: View {
    private let radius: CGFloat
    private let content: Content

    public init(radius: CGFloat = Round.large, @ViewBuilder content: () -> Content) {
        self.radius = radius
        self.content = content()
    }

    public var body: some View {
        content
            .environment(\.glassRoom, .panel)
            .glass(RoundedRectangle(cornerRadius: radius, style: .continuous))
    }
}

/// 떨어져 놓인 유리 단추 여럿. 한 번에 그려 가볍고, 가까워지면 서로 붙는다.
public struct GlassRow<Content: View>: View {
    private let gap: CGFloat
    private let content: Content

    public init(gap: CGFloat = Space.small, @ViewBuilder content: () -> Content) {
        self.gap = gap
        self.content = content()
    }

    public var body: some View {
        GlassEffectContainer(spacing: gap / 2) {
            HStack(spacing: gap) { content }
        }
    }
}
