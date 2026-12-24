#if os(macOS)
import PlopDesign
import SwiftUI

/// 찾아서 온 설정 줄이 놓인 자리와, 그 아래에 할 말.
struct SettingSpot: Equatable {
    let anchor: Anchor<CGRect>
    let words: String?

    struct Key: PreferenceKey {
        static var defaultValue: SettingSpot? { nil }
        static func reduce(value: inout SettingSpot?, nextValue: () -> SettingSpot?) { value = value ?? nextValue() }
    }
}

extension View {
    /// 찾아서 온 줄만 밝게 두고 이 그림 전체를 어둡게 한다. 설정이 뜨는 창에 한 번 붙인다.
    public func spotlit() -> some View {
        overlayPreferenceValue(SettingSpot.Key.self) { spot in
            GeometryReader { room in
                if let spot { SpotDim(hole: room[spot.anchor], words: spot.words).transition(.opacity) }
            }
            .animation(.easeOut(duration: 0.18), value: spot)
            .allowsHitTesting(false)
        }
    }
}

private struct SpotDim: View {
    let hole: CGRect
    let words: String?

    var body: some View {
        ZStack(alignment: .topLeading) {
            Path { path in
                // 창의 가장자리까지 넉넉히
                path.addRect(CGRect(x: -4000, y: -4000, width: 12000, height: 12000))
                path.addRoundedRect(in: hole, cornerSize: CGSize(width: 12, height: 12), style: .continuous)
            }
            .fill(.black.opacity(0.4), style: FillStyle(eoFill: true))
            .accessibilityHidden(true)
            if let words { SpotWord(words).position(x: hole.midX, y: hole.maxY + 28) }
        }
    }
}

/// 밝은 자리 곁의 한 줄.
struct SpotWord: View {
    private let words: String
    init(_ words: String) { self.words = words }

    var body: some View {
        Text(words).type(14, .semibold).foregroundStyle(Tone.strong).fixedSize()
            .padding(.horizontal, 16)
            .frame(height: 38)
            .background(Tone.page, in: Capsule())
            .overlay { Capsule().strokeBorder(Tone.edge, lineWidth: 0.5) }
    }
}
#endif
