import SwiftUI

extension AnyTransition {
    /// 단추 자리에서 맺힌 유리 방울이 판으로 커진다. 닫힐 때는 튀지 않고 그 자리로 돌아간다. 안에 있는 `Bloom` 이 그린다.
    static func bloom(calm: Bool) -> AnyTransition {
        let grow = AnyTransition.modifier(active: Growing(grown: 0), identity: Growing(grown: 1))
        return .asymmetric(
            insertion: grow.animation(calm ? .easeOut(duration: 0.12) : .spring(duration: 0.46, bounce: 0.2)),
            removal: grow.animation(calm ? .easeOut(duration: 0.12) : .spring(duration: 0.29, bounce: 0)))
    }
}

private extension EnvironmentValues {
    /// 판이 얼마나 자랐나.
    @Entry var grown: CGFloat = 1
}

/// 자리를 손수 정하는 놓임새(`BloomLayout`)의 속에는 나타나는 움직임이 닿지 않는다. 바깥에서 받아 안으로 알린다.
private struct Growing: ViewModifier, Animatable {
    var grown: CGFloat

    nonisolated var animatableData: CGFloat {
        get { grown }
        set { grown = newValue }
    }

    func body(content: Content) -> some View { content.environment(\.grown, grown) }
}

/// 유리만 커지고 글은 처음부터 제 크기로 놓여 있다. 글까지 늘이면 자라는 내내 흔들려 보인다.
struct Bloom: ViewModifier {
    /// 화면 좌표로 적은 단추의 자리.
    let seed: CGRect
    let calm: Bool
    @Environment(\.grown) private var progress
    @Environment(\.accessibilityReduceTransparency) private var solid

    private var isPlain: Bool { calm || seed.isEmpty }
    /// 크기는 끝을 살짝 넘었다 돌아와도 되지만 글의 진하기는 그러지 않는다.
    private var grown: CGFloat { isPlain ? 1 : max(0, progress) }
    private var seen: CGFloat { isPlain ? 1 : min(1, max(0, (grown - 0.35) / 0.62)) }

    func body(content: Content) -> some View {
        content
            .scaleEffect(0.85 + 0.15 * seen)
            .blur(radius: (1 - seen) * 5)
            .opacity(seen)
            .mask { drop { $0 } }
            .background { drop { shape in glass(shape) }.shadow(color: .black.opacity(0.13), radius: 4 + 12 * grown, y: 6 * grown) }
            .opacity(isPlain ? progress : min(1, grown * 6))
    }

    @ViewBuilder private func glass(_ shape: RoundedRectangle) -> some View {
        if solid { shape.fill(Tone.page) } else { Color.clear.glassEffect(.regular, in: shape) }
    }

    private func drop<V: View>(@ViewBuilder _ face: @escaping (RoundedRectangle) -> V) -> some View {
        GeometryReader { space in
            let whole = CGRect(origin: .zero, size: space.size)
            let origin = space.frame(in: .global).origin
            let from = isPlain ? whole : seed.offsetBy(dx: -origin.x, dy: -origin.y).insetBy(dx: 5, dy: 5)
            let size = CGSize(width: mix(from.width, whole.width), height: mix(from.height, whole.height))
            face(RoundedRectangle(cornerRadius: round(size), style: .continuous))
                .frame(width: max(0, size.width), height: max(0, size.height))
                .position(x: mix(from.midX, whole.midX), y: mix(from.midY, whole.midY))
        }
    }

    /// 떠오르는 동안은 끝이 동그랗다가 판이 되며 각이 선다.
    private func round(_ size: CGSize) -> CGFloat { 23 + (min(size.width, size.height) / 2 - 23) * min(1, max(0, (1 - grown) * 2.6)) }
    private func mix(_ from: CGFloat, _ to: CGFloat) -> CGFloat { from + (to - from) * grown }
}

/// 작성칸 바로 위에, 작성칸의 너비로. 글자판이 오르내리거나 찾은 것이 바뀌면 그 자리에서 맞춘다.
struct BloomLayout: Layout {
    let bar: CGRect

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let panel = subviews.first else { return }
        let width = min(max(1, bounds.width - 16), min(390, max(290, bar.width)))
        let bottom = min(bounds.height - 5, max(148, bar.minY - 7))
        let wanted = panel.sizeThatFits(ProposedViewSize(width: width, height: nil)).height
        let size = CGSize(width: width, height: max(118, min(wanted, bottom - 7)))
        let left = min(bounds.width - width - 8, max(8, bar.minX))
        panel.place(at: CGPoint(x: bounds.minX + left, y: bounds.minY + bottom - size.height), proposal: ProposedViewSize(size))
    }
}
