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

extension EnvironmentValues {
    /// 유리 덩어리 안인지. 안쪽 단추는 제 유리를 버린다.
    @Entry var inGlass = false
}

/// 그림 단추 여럿을 유리 한 덩어리로 묶는다. `GlassGroup { GlassButton(.search, "찾기") { … } … }`
public struct GlassGroup<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) { self.content = content() }

    public var body: some View {
        HStack(spacing: 0) { content }
            .environment(\.inGlass, true)
            .glass(Capsule())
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
