import SwiftUI

public extension EnvironmentValues {
    /// 화면이 놓인 바탕의 색. 위아래 막대가 이 색으로 내용을 지운다. Mac 의 목록 칸처럼 창의 바닥에 바로 놓이면 바꿔 준다.
    @Entry var ground = Tone.page
    /// 아래 탭 위에 놓인 화면(아이폰). 밀어 넣은 화면에는 탭이 없다.
    @Entry var isOverTabs = false
}

public extension View {
    /// 앱의 맨 바깥에 한 번. 바탕 글씨와 색, 작은 메뉴가 뜰 자리를 깐다.
    func groundwork() -> some View {
        type(.body)
            .foregroundStyle(Tone.text)
            .tint(Tone.strong)
            .popups()
            .questions()
    }

    /// 위 막대. 내용은 막대 밑으로 들어가고, 높이는 막대가 스스로 정한다. on 은 그 화면의 바탕색이고, 안 주면 `ground` 를 따른다.
    /// Mac 은 밑에 든 내용을 바탕색으로 지운다. 아이폰은 굴렸을 때만 `HeadBar` 가 비치는 띠를 깐다.
    func topBar<Bar: View>(on ground: Color? = nil, @ViewBuilder _ bar: () -> Bar) -> some View {
        safeAreaInset(edge: .top, spacing: 0) {
            bar().frame(maxWidth: .infinity).background { if isMac { Veil(edge: .top, own: ground) } }
        }
    }

    /// 아래 막대. 높이를 스스로 재서 내용이 가리지 않는다. 글자가 커지거나 작성칸이 자라도 따라간다.
    func bottomBar<Bar: View>(on ground: Color? = nil, @ViewBuilder _ bar: () -> Bar) -> some View {
        safeAreaInset(edge: .bottom, spacing: 0) { FootBar(ground: ground, bar: bar()) }
    }

    /// 화면이 손수 놓은 아래 막대(Mac 첫 화면의 작성칸). 짧은 알림이 이것을 가리지 않고 그 위에 뜬다.
    func standsLow() -> some View { anchorPreference(key: BottomBarPlace.self, value: .bounds) { [$0] } }
}

/// 아래 막대들이 놓인 자리. 짧은 알림이 이것을 보고 막대를 가리지 않게 그 위에 뜬다. 넓은 창에는 칸마다 하나씩 있다.
struct BottomBarPlace: PreferenceKey {
    static let defaultValue: [Anchor<CGRect>] = []
    static func reduce(value: inout [Anchor<CGRect>], nextValue: () -> [Anchor<CGRect>]) { value += nextValue() }
}

private struct FootBar<Bar: View>: View {
    let ground: Color?
    let bar: Bar
    @Environment(\.barStand) private var stand

    var body: some View {
        bar
            .handed(to: stand, on: ground)
            .clearsKeys()
            .frame(maxWidth: .infinity)
            .background { Veil(edge: .bottom, own: ground).opacity(stand?.isHeld == true ? 0 : 1) }
            .standsLow()
    }
}

/// 막대 뒤의 바탕. 시스템의 막대 효과는 유리 밑의 글이 그대로 비쳐 작성칸의 글과 겹친다. 바탕색으로 지우면 또렷하고, 흐리지 않아 가볍다.
private struct Veil: View {
    let edge: VerticalEdge
    let own: Color?
    @Environment(\.ground) private var around
    @Environment(\.isOverTabs) private var isOverTabs

    var body: some View {
        Group {
            if isMac {
                VStack(spacing: 0) {
                    if edge == .bottom { slope }
                    ground
                    if edge == .top { slope }
                }
                .padding(.bottom, edge == .top ? -14 : 0)
            } else if isOverTabs {
                mist.padding(.top, -16)
                    // 글자판은 반쯤 비친다. 그 뒤로는 목록이 지나가지 않고 바탕만 있다
                    .overlay(alignment: .bottom) { ground.ignoresSafeArea(edges: .bottom).frame(height: 1) }
            } else {
                haze
            }
        }
        // 글자판 뒤까지 늘이면 비탈이 그만큼 길어져, 칸 위의 한 줄이 목록의 글과 겹쳐 보인다
        .ignoresSafeArea(isOverTabs ? .container : .all, edges: edge == .top ? .top : .bottom)
        .allowsHitTesting(false)
    }

    /// 아이폰의 아래. 줄이 유리 칸 밑으로 들어가며 서서히 사라진다.
    private var mist: some View {
        LinearGradient(
            stops: [.init(color: ground.opacity(0), location: 0), .init(color: ground.opacity(0.94), location: 0.27), .init(color: ground, location: 0.82)],
            startPoint: .top, endPoint: .bottom
        )
    }

    /// 밀어 넣은 화면의 아래. 칸 바로 위까지 또렷하고 칸 뒤에서 짧게 사라진다.
    private var haze: some View {
        LinearGradient(stops: [.init(color: ground.opacity(0), location: 0), .init(color: ground, location: 0.3)], startPoint: .top, endPoint: .bottom)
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

/// 위 막대의 왼쪽 단추.
public enum HeadLead {
    /// 이름은 앞 화면의 것("‹ 설정"). 없으면 꺾쇠만 둔다.
    case back(String? = nil, () -> Void)
    /// 서랍을 연다.
    case menu(() -> Void)
}

/// 위 막대의 바탕(아이폰).
public enum HeadBand: Sendable {
    /// 내용이 아직 맨 위라 아무것도 없다.
    case clear
    /// 밑으로 지나가는 내용이 흐리게 비치는 띠와 아래 선.
    case veil
    /// 스크롤을 알 수 없는 화면. 바탕색으로 막는다.
    case solid
}

/// 화면 위의 이름과 단추. 아이폰의 이름은 가운데, 작은 글이 함께 있거나 Mac 이면 왼쪽.
/// `.topBar { HeadBar("설정", lead: .back { close() }) { GlassButton(.dots, "더 보기") { … } } }`
public struct HeadBar<Tail: View>: View {
    private let title: String
    private let kicker: String?
    private let emblem: Bool
    private let shown: Bool
    private let band: HeadBand
    private let lead: HeadLead?
    private let tail: Tail
    @Environment(\.ground) private var ground

    /// kicker 는 이름과 나란한 작은 글(프로젝트 이름). shown 이 거짓이면 이름을 감춘다. 큰 제목이 아직 보일 때 쓴다.
    /// emblem 이면 이름을 프로젝트의 그림과 함께 유리 알약에 담는다(아이폰의 방).
    public init(
        _ title: String, kicker: String? = nil, emblem: Bool = false, shown: Bool = true, band: HeadBand = .clear, lead: HeadLead? = nil,
        @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.title = title
        self.kicker = kicker
        self.emblem = emblem
        self.shown = shown
        self.band = band
        self.lead = lead
        self.tail = tail()
    }

    public var body: some View {
        // 두 줄짜리(스레드)는 뒤로 단추에 조금 더 붙고, 긴 이름은 오른쪽 단추의 빈자리까지 쓴다
        BarLayout(centered: centered, gap: isPair ? 8 : 10, tail: isPair ? 0 : 10) {
            ZStack { if let lead { LeadButton(lead: lead, firm: emblem) } }
            Group { if emblem { pill } else { words } }
            .lineLimit(1)
            .opacity(shown ? 1 : 0)
            .animation(Move.small, value: shown)
            GlassRow(gap: pick(6, 2)) { tail }
        }
        .padding(.leading, emblem ? 16 : pick(16, 8))
        .padding(.trailing, emblem ? 16 : isPair ? 6 : pick(16, 8))
        .frame(minHeight: Extent.bar)
        .padding(.vertical, pick(4, 0))
        // 두 줄이면 작은 글이 판의 가장자리에 닿는다
        .padding(.top, isMac && kicker != nil ? 4 : 0)
        .background { if !isMac { under } }
    }

    private var centered: Bool { !isMac && kicker == nil }
    private var isPair: Bool { !isMac && kicker != nil }

    private var words: some View {
        VStack(alignment: centered ? .center : .leading, spacing: 0) {
            if let kicker { Text(kicker).type(.tag, .regular).foregroundStyle(Tone.faint) }
            Text(title).type(.head).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
        }
    }

    private var pill: some View {
        HStack(spacing: 8) {
            ProjectMark(title, 14, .medium).foregroundStyle(Tone.faint).frame(width: 30, height: 30).background(Tone.fill, in: Circle())
            Text(title).type(.body, .medium).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
        }
        .padding(.leading, 7)
        .padding(.trailing, 16)
        .frame(minHeight: Extent.touch)
        .glass(Capsule())
    }

    private var under: some View {
        ZStack(alignment: .bottom) {
            switch band {
            case .clear: EmptyView()
            case .veil:
                Rectangle().fill(.ultraThinMaterial)
                Rectangle().fill(ground.opacity(0.82))
                Hairline()
            case .solid: Rectangle().fill(ground)
            }
        }
        .ignoresSafeArea(edges: .top)
        .animation(.easeOut(duration: 0.2), value: band)
        .allowsHitTesting(false)
    }
}

private struct LeadButton: View {
    let lead: HeadLead
    /// 유리 알약과 나란한 단추. 꺾쇠가 조금 굵다.
    var firm = false

    var body: some View {
        switch lead {
        case .back(let name?, let action) where !isMac:
            Button(action: action) {
                HStack(spacing: 2) {
                    Glyph(.back, 19, .medium)
                    Text(name).type(.row, .medium).lineLimit(1)
                }
                .foregroundStyle(Tone.strong)
                .padding(.leading, 6)
                .padding(.trailing, 10)
                .frame(minHeight: Extent.touch)
                .glass(Capsule(), interactive: true)
            }
            .buttonStyle(.plain)
        case .back(_, let action) where firm:
            Button(action: action) {
                Glyph(.back, 18, .medium).foregroundStyle(Tone.strong).frame(width: Extent.touch, height: Extent.touch).glass(Circle(), interactive: true)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(String(localized: "뒤로", bundle: .module))
        case .back(_, let action): GlassButton(.back, String(localized: "뒤로", bundle: .module), action: action)
        case .menu(let action): GlassButton(.menu, String(localized: "메뉴", bundle: .module), action: action)
        }
    }
}

/// 왼쪽, 가운데, 오른쪽. 가운데 글은 화면 한가운데에 두되 양옆과 겹치면 줄인다.
private struct BarLayout: Layout {
    let centered: Bool
    /// 이름의 왼쪽과 오른쪽에 비우는 만큼.
    let gap: CGFloat
    let tail: CGFloat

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
        let to = bounds.maxX - (right.width > 0 ? right.width + tail : 0)
        let wanted = min(subviews[1].sizeThatFits(.unspecified).width, max(0, to - from))
        let middle = min(max(bounds.midX - wanted / 2, from), to - wanted)
        subviews[1].place(
            at: CGPoint(x: centered ? middle : from, y: bounds.midY), anchor: .leading,
            proposal: ProposedViewSize(width: wanted, height: bounds.height)
        )
    }
}
