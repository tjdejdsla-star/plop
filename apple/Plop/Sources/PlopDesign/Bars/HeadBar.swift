import SwiftUI

public extension EnvironmentValues {
    /// 화면이 놓인 바탕의 색. 위아래 막대가 이 색으로 내용을 지운다. Mac 의 목록 칸처럼 창의 바닥에 바로 놓이면 바꿔 준다.
    @Entry var ground = Tone.page
}

public extension View {
    /// 앱의 맨 바깥에 한 번. 바탕 글씨와 색, 작은 메뉴가 뜰 자리를 깐다.
    func groundwork() -> some View {
        type(.body)
            .foregroundStyle(Tone.text)
            .tint(Tone.strong)
            .popups()
    }

    /// 위 막대. 내용은 막대 밑으로 들어가며 사라지고, 높이는 막대가 스스로 정한다. on 은 그 화면의 바탕색이고, 안 주면 `ground` 를 따른다.
    func topBar<Bar: View>(on ground: Color? = nil, @ViewBuilder _ bar: () -> Bar) -> some View {
        safeAreaInset(edge: .top, spacing: 0) { bar().frame(maxWidth: .infinity).background { Veil(edge: .top, own: ground) } }
    }

    /// 아래 막대. 높이를 스스로 재서 내용이 가리지 않는다. 글자가 커지거나 작성칸이 자라도 따라간다.
    func bottomBar<Bar: View>(on ground: Color? = nil, @ViewBuilder _ bar: () -> Bar) -> some View {
        safeAreaInset(edge: .bottom, spacing: 0) {
            bar()
                .frame(maxWidth: .infinity)
                .background { Veil(edge: .bottom, own: ground) }
                .anchorPreference(key: BottomBarPlace.self, value: .bounds) { [$0] }
        }
    }
}

/// 아래 막대들이 놓인 자리. 짧은 알림이 이것을 보고 막대를 가리지 않게 그 위에 뜬다. 넓은 창에는 칸마다 하나씩 있다.
struct BottomBarPlace: PreferenceKey {
    static let defaultValue: [Anchor<CGRect>] = []
    static func reduce(value: inout [Anchor<CGRect>], nextValue: () -> [Anchor<CGRect>]) { value += nextValue() }
}

/// 막대 뒤의 바탕. 시스템의 막대 효과는 유리 밑의 글이 그대로 비쳐 작성칸의 글과 겹친다. 바탕색으로 지우면 또렷하고, 흐리지 않아 가볍다.
private struct Veil: View {
    let edge: VerticalEdge
    let own: Color?
    @Environment(\.ground) private var around

    var body: some View {
        VStack(spacing: 0) {
            if edge == .bottom { slope }
            ground
            if edge == .top { slope }
        }
        .padding(.bottom, edge == .top ? -14 : 0)
        .ignoresSafeArea(edges: edge == .top ? .top : .bottom)
        .allowsHitTesting(false)
    }

    private var ground: Color { own ?? around }

    private var slope: some View {
        LinearGradient(
            colors: [ground.opacity(0), ground],
            startPoint: edge == .top ? .bottom : .top, endPoint: edge == .top ? .top : .bottom
        )
        .frame(height: 20)
    }
}

/// 화면 위의 이름과 단추. 아이폰의 이름은 가운데, 작은 글이 함께 있거나 Mac 이면 왼쪽. 두 줄은 자리를 많이 쓴다.
/// `.topBar { HeadBar("설정", back: { close() }) { GlassButton(.dots, "더 보기") { … } } }`
public struct HeadBar<Tail: View>: View {
    private let title: String
    private let kicker: String?
    private let shown: Bool
    private let back: (() -> Void)?
    private let tail: Tail

    /// kicker 는 이름 위의 작은 글(프로젝트 이름). shown 이 거짓이면 이름을 감춘다. 큰 제목이 아직 보일 때 쓴다.
    public init(
        _ title: String, kicker: String? = nil, shown: Bool = true, back: (() -> Void)? = nil,
        @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.title = title
        self.kicker = kicker
        self.shown = shown
        self.back = back
        self.tail = tail()
    }

    public var body: some View {
        BarLayout(centered: centered) {
            ZStack { if let back { GlassButton(.back, String(localized: "뒤로", bundle: .module), action: back) } }
            VStack(alignment: centered ? .center : .leading, spacing: 0) {
                if let kicker { Text(kicker).type(.tag, .regular).foregroundStyle(Tone.faint) }
                Text(title).type(.head).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            }
            .lineLimit(1)
            .opacity(shown ? 1 : 0)
            .animation(Move.small, value: shown)
            GlassRow(gap: 6) { tail }
        }
        .padding(.horizontal, pick(12, 16))
        .frame(minHeight: Extent.bar)
        .padding(.vertical, pick(0, 4))
        // 두 줄이면 작은 글이 판의 가장자리에 닿는다
        .padding(.top, isMac && kicker != nil ? 4 : 0)
    }

    private var centered: Bool { !isMac && kicker == nil }
}

/// 왼쪽, 가운데, 오른쪽. 가운데 글은 화면 한가운데에 두되 양옆과 겹치면 줄인다.
private struct BarLayout: Layout {
    let centered: Bool
    private let gap: CGFloat = 10

    init(centered: Bool) { self.centered = centered }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let height = subviews.map { $0.sizeThatFits(.unspecified).height }.max() ?? 0
        return CGSize(width: proposal.replacingUnspecifiedDimensions().width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 3 else { return }
        let left = subviews[0].sizeThatFits(.unspecified)
        let right = subviews[2].sizeThatFits(.unspecified)
        subviews[0].place(at: CGPoint(x: bounds.minX, y: bounds.midY), anchor: .leading, proposal: .unspecified)
        subviews[2].place(at: CGPoint(x: bounds.maxX, y: bounds.midY), anchor: .trailing, proposal: .unspecified)
        let from = bounds.minX + (left.width > 0 ? left.width + gap : 0)
        let to = bounds.maxX - (right.width > 0 ? right.width + gap : 0)
        let wanted = min(subviews[1].sizeThatFits(.unspecified).width, max(0, to - from))
        let middle = min(max(bounds.midX - wanted / 2, from), to - wanted)
        subviews[1].place(
            at: CGPoint(x: centered ? middle : from, y: bounds.midY), anchor: .leading,
            proposal: ProposedViewSize(width: wanted, height: bounds.height)
        )
    }
}
