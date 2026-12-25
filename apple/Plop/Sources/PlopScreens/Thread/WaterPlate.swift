import PlopDesign
import SwiftUI

extension View {
    /// 내 말의 판: 안 여백과 회색 바탕.
    func minePlate() -> some View {
        #if os(macOS)
        modifier(MinePlate())
        #else
        padding(.horizontal, TalkSize.side).padding(.vertical, TalkSize.words).background(Tone.fill, in: .bubble)
        #endif
    }

    /// 물방울 말풍선. 속은 바탕이 그대로 비치고 가장자리에만 물이 도톰하다. 밝을 때는 왼쪽 위가 그늘지고 오른쪽 아래가 빛난다.
    /// 첫 화면의 물 말풍선과 같은 모양이지만, 줄이 많은 대화에서도 가볍게 그리도록 시스템의 그림자만 쓴다.
    func waterPlate() -> some View { modifier(WaterPlate()) }
}

private struct WaterPlate: ViewModifier {
    @Environment(\.colorScheme) private var light

    func body(content: Content) -> some View {
        content
            .background {
                Group { if light == .dark { Bubble().fill(night) } else { Bubble().fill(day) } }
                    .overlay(alignment: .topLeading) { glint }
            }
            .contentShape(.bubble)
    }

    private var day: some ShapeStyle {
        Tone.page
            .shadow(.inner(color: .white, radius: 0.8, x: -1.8, y: -2.2))
            .shadow(.inner(color: .black.opacity(0.5), radius: 1.1, x: 0.8, y: 1.2))
            .shadow(.drop(color: .black.opacity(0.09), radius: 4, x: 1.5, y: 3))
    }

    private var night: some ShapeStyle {
        Tone.page
            .shadow(.inner(color: .white.opacity(0.45), radius: 1.4))
            .shadow(.inner(color: .white.opacity(0.2), radius: 3.5, x: -0.8, y: -1))
            .shadow(.drop(color: .white.opacity(0.14), radius: 2, y: 1))
    }

    /// 왼쪽 위에 맺힌 작은 빛.
    private var glint: some View {
        Capsule()
            .fill(.white.opacity(light == .dark ? 0.6 : 0.95))
            .frame(width: 9, height: 3)
            .blur(radius: 0.8)
            .rotationEffect(.degrees(-38))
            .offset(x: 6, y: 6)
    }
}
