import SwiftUI

/// AI 가 답을 고민할 때만 쓰는 점 셋. 불러오는 자리에는 `Skeleton` 을 쓴다.
public struct ThinkingDots: View {
    public init() {}

    public var body: some View {
        LoopMark(.dots(side: 7, gap: 5, color: Shade.muted))
            .frame(width: 34, height: 20)
            .accessibilityElement()
            .accessibilityLabel(String(localized: "생각하는 중", bundle: .module))
    }
}

/// 답을 쓰는 동안 숨 쉬는 작은 점.
public struct BreathDot: View {
    private let side: CGFloat

    public init(_ side: CGFloat = 5) { self.side = side }

    public var body: some View {
        LoopMark(.breath(radius: side / 2, color: Shade.muted)).frame(width: side, height: side).accessibilityHidden(true)
    }
}

/// 불러오는 자리의 뼈대 한 줄. 너비를 주지 않으면 자리를 채운다.
public struct Skeleton: View {
    private let width: CGFloat?
    private let height: CGFloat
    private let radius: CGFloat

    public init(width: CGFloat? = nil, height: CGFloat = 12, radius: CGFloat = 6) {
        self.width = width
        self.height = height
        self.radius = radius
    }

    public var body: some View {
        LoopMark(.breath(radius: radius, color: Shade.chosen))
            .frame(width: width, height: height)
            .frame(maxWidth: width == nil ? .infinity : nil)
            .accessibilityHidden(true)
    }
}

/// 목록을 불러오는 동안의 줄들. 진짜 줄과 높이가 같아 바뀔 때 움직이지 않는다.
public struct SkeletonRows: View {
    private let count: Int
    private let tall: Bool
    @Environment(\.rowRoom) private var room

    public init(_ count: Int = 5, tall: Bool = true) {
        self.count = count
        self.tall = tall
    }

    public var body: some View {
        VStack(spacing: 0) {
            ForEach(0..<count, id: \.self) { index in
                HStack(spacing: room.gap) {
                    Skeleton(width: 10, height: 10, radius: 5).frame(width: Mark.slot)
                    VStack(alignment: .leading, spacing: 8) {
                        Skeleton(width: [168, 124, 196, 142][index % 4], height: 11)
                        if tall { Skeleton(width: [220, 182, 148, 236][index % 4], height: 9) }
                    }
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, room.side)
                .frame(height: tall ? room.tall : room.height)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(String(localized: "불러오는 중", bundle: .module))
    }
}

/// 아직 아무것도 없는 자리. `Blank("아직 메모가 없어요", .memo) { GlassButton(…) }`
public struct Blank<Action: View>: View {
    private let title: String
    private let icon: Icon
    private let sub: String?
    private let action: Action

    public init(_ title: String, _ icon: Icon, sub: String? = nil, @ViewBuilder action: () -> Action = { EmptyView() }) {
        self.title = title
        self.icon = icon
        self.sub = sub
        self.action = action()
    }

    public var body: some View {
        VStack(spacing: Space.medium) {
            Glyph(icon, 26, .light).foregroundStyle(Tone.trace).padding(.bottom, Space.tight)
            Text(title).type(.row, .semibold).foregroundStyle(Tone.text)
            if let sub { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
            action.padding(.top, Space.small)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: 320)
        .padding(.horizontal, Space.far)
        .padding(.vertical, Space.huge)
        .frame(maxWidth: .infinity)
    }
}
