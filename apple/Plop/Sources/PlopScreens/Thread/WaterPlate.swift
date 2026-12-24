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

    /// 물방울 말풍선. 가운데는 바탕이 비치고 가장자리로 갈수록 물이 두꺼워진다. 어두울 때는 가장자리가 빛을 받는다.
    /// 첫 화면의 물 말풍선과 같은 모양이지만, 줄이 많은 대화에서도 가볍게 그리도록 시스템의 그림자만 쓴다.
    func waterPlate() -> some View { modifier(WaterPlate()) }
}

private struct WaterPlate: ViewModifier {
    @Environment(\.colorScheme) private var light

    func body(content: Content) -> some View {
        content
            .background {
                Bubble()
                    .fill(base.shadow(.inner(color: bank, radius: 7, x: -0.5, y: -1.5)).shadow(.drop(color: cast, radius: 5, x: 0.5, y: 2)))
                    .overlay { Bubble().strokeBorder(rim, lineWidth: isDark ? 0.8 : 1) }
            }
            .contentShape(.bubble)
    }

    private var isDark: Bool { light == .dark }
    private var base: Color { isDark ? Color(white: 0.115) : .white }
    private var bank: Color { isDark ? .white.opacity(0.20) : .black.opacity(0.10) }
    private var cast: Color { .black.opacity(isDark ? 0 : 0.10) }

    /// 위의 왼쪽에서 빛이 든다.
    private var rim: LinearGradient {
        LinearGradient(
            colors: isDark ? [.white.opacity(0.36), .white.opacity(0.10), .white.opacity(0.22)] : [.white, .black.opacity(0.05), .black.opacity(0.09)],
            startPoint: .topLeading, endPoint: .bottomTrailing)
    }
}
