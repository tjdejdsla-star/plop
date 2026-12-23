import SwiftUI

public extension View {
    /// 맨 아래에서 멀어지면 내려가기 단추를 띄운다. 대화의 ScrollView 에 붙이고, 아래 막대보다 먼저 붙인다.
    /// `ScrollView { … }.toBottom($place).bottomBar { … }`
    func toBottom(_ place: Binding<ScrollPosition>, away: CGFloat = 160) -> some View {
        modifier(ToBottom(place: place, away: away))
    }
}

private struct ToBottom: ViewModifier {
    @Binding var place: ScrollPosition
    let away: CGFloat
    @State private var far = false

    func body(content: Content) -> some View {
        content
            .scrollPosition($place)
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
            withAnimation(pick(.easeOut(duration: 0.25), .smooth(duration: 0.4))) { place.scrollTo(edge: .bottom) }
        }
        .contentShape(Circle().inset(by: -6))
        .transition(.scale(scale: 0.85).combined(with: .opacity))
    }
}
