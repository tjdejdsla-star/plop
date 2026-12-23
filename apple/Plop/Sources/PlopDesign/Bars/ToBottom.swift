import SwiftUI

public extension View {
    /// 대화의 스크롤. 맨 아래에서 시작하고, 맨 아래를 보고 있으면 글이 늘거나 글자판이 올라와도 거기 머문다.
    /// 위를 읽고 있으면 그대로 두고 내려가기 단추를 띄운다. 아래 막대보다 먼저 붙인다.
    /// `@State private var place = ScrollPosition()` 으로 시작한다. 처음부터 `edge: .bottom` 을 주면 글이 늘 때 따라가지 않는다.
    /// `ScrollView { … }.toBottom($place).bottomBar { … }`
    func toBottom(_ place: Binding<ScrollPosition>, away: CGFloat = 160) -> some View {
        modifier(ToBottom(place: place, away: away))
    }
}

private struct ToBottom: ViewModifier {
    @Binding var place: ScrollPosition
    let away: CGFloat
    @State private var far = false
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        content
            .scrollPosition($place)
            .defaultScrollAnchor(.bottom, for: .initialOffset)
            .defaultScrollAnchor(.bottom, for: .sizeChanges)
            .scrollDismissesKeyboard(.interactively)
            .onScrollGeometryChange(for: Bool.self) { space in
                space.contentSize.height + space.contentInsets.bottom - space.visibleRect.maxY > away
            } action: { _, now in
                far = now
            }
            .livelyScroll()
            .overlay(alignment: .bottom) {
                ZStack { if far { button } }
                    .padding(.bottom, 10)
                    .animation(Move.small, value: far)
            }
    }

    private var button: some View {
        GlassButton(.bottom, String(localized: "맨 아래로", bundle: .module), size: pick(.regular, .small)) {
            withAnimation(calm ? nil : .smooth(duration: pick(0.25, 0.4))) { place.scrollTo(edge: .bottom) }
        }
        .contentShape(Circle().inset(by: -6))
        .transition(.scale(scale: 0.85).combined(with: .opacity))
    }
}
