import PlopDesign
import SwiftUI

/// 첫 실행과 잇기의 한 장면: 가운데에 그림과 말, 아래 손 닿는 곳에 단추. 글이 커지면 가운데가 구른다.
public struct StartScene<Mark: View, Middle: View, Acts: View>: View {
    private let title: String
    private let sub: String?
    private let mark: Mark
    private let middle: Middle
    private let acts: Acts

    public init(
        _ title: String, sub: String? = nil, @ViewBuilder mark: () -> Mark,
        @ViewBuilder middle: () -> Middle = { EmptyView() }, @ViewBuilder acts: () -> Acts
    ) {
        self.title = title
        self.sub = sub
        self.mark = mark()
        self.middle = middle()
        self.acts = acts()
    }

    public var body: some View {
        GeometryReader { room in
            ScrollView {
                VStack(spacing: Space.wide) {
                    mark
                    VStack(spacing: Space.small) {
                        Text(title).type(.title).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                        if let sub { Text(sub).type(.row).foregroundStyle(Tone.muted) }
                    }
                    .multilineTextAlignment(.center)
                    middle
                }
                .frame(maxWidth: Self.width)
                .padding(.horizontal, Space.wide)
                .padding(.vertical, Space.large)
                .frame(maxWidth: .infinity, minHeight: room.size.height)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .bottomBar {
            VStack(spacing: Space.small) { acts }
                .frame(maxWidth: Self.width)
                .padding(.horizontal, Space.wide)
                .padding(.vertical, Space.medium)
                .frame(maxWidth: .infinity)
        }
        .background(Tone.page)
    }

    private static var width: CGFloat { 420 }
}

/// 나란한 두 단추. 글이 아주 크면 위아래로 놓는다.
struct Halves<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.dynamicTypeSize) private var size

    var body: some View {
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: Space.small)) : AnyLayout(HStackLayout(spacing: Space.small))
        layout { content }
    }
}

/// 장면 가운데의 그림.
public struct StartMark: View {
    private let icon: Icon
    private let turn: Bool

    public init(_ icon: Icon, turn: Bool = false) {
        self.icon = icon
        self.turn = turn
    }

    public var body: some View {
        Glyph(icon, 34, .light)
            .foregroundStyle(turn ? Tone.turnInk : Tone.strong)
            .frame(width: 92, height: 92)
            .background(turn ? Tone.turnFill : Tone.card, in: Circle())
            .overlay { Circle().strokeBorder(Tone.line, lineWidth: 0.5) }
    }
}
