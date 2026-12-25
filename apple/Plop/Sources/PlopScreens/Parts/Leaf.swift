import PlopDesign
import SwiftUI

/// 아이폰에서 화면의 이름이 놓이는 꼴. Mac 은 모두 칸의 머리에 그린다.
public enum LeafLook: Sendable, Equatable {
    /// 내용의 첫머리에 큰 이름. 굴려서 사라지면 위 막대 가운데에 작게 나온다.
    case page
    /// 위 막대 가운데에 늘 작게. 이름보다 내용이 먼저인 첫 화면들.
    case plain
    /// 내용이 제 이름을 스스로 그린다(`BigName`). 굴리면 위 막대에 작게 나온다.
    case own
    /// 뒤로 단추 옆 왼쪽에, 작은 글과 두 줄로. 대화가 있는 화면.
    case side
    /// 이름 없이 단추만. 맨 위에 찾는 칸이 있는 화면.
    case bare
    /// 크게 보는 화면. 두 줄짜리 이름이 유리 알약에 담겨 내용 위에 뜬다.
    case view(isShown: Bool)
}

/// 화면 하나의 틀: 이름과 단추가 있는 위 막대, 그 아래 내용.
///
///     Leaf(say("메모"), .plain) {
///         Column { … }
///     } tail: {
///         BarButton(.plus, say("새 메모")) { … }
///     }
public struct Leaf<Content: View, Tail: View>: View {
    private let title: String
    private let kicker: String?
    private let look: LeafLook
    private let back: String?
    private let emblem: Bool
    private let width: CGFloat
    private let content: Content
    private let tail: Tail
    /// 내용이 이름만큼 굴러 올라갔는지. 구르는 것을 알리지 않는 화면이면 nil.
    @State private var lifted: Bool?
    /// 화면이 뜨고 조금 지났다. 구르는 것이 스스로 알릴 틈을 준 뒤다.
    @State private var isSettled = false
    @Environment(\.isRising) private var isRising
    @Environment(\.leave) private var leave
    @Environment(\.openDrawer) private var openDrawer

    /// kicker 는 이름과 나란한 작은 글(프로젝트 이름), back 은 뒤로 단추에 적을 앞 화면의 이름.
    /// width 는 내용의 너비로, 넓은 Mac 창에서 이름과 단추가 내용과 한 줄에 선다. 칸을 다 쓰는 화면은 `.infinity`.
    public init(
        _ title: String, _ look: LeafLook = .page, kicker: String? = nil, back: String? = nil, emblem: Bool = false, width: CGFloat = Extent.home,
        @ViewBuilder content: () -> Content, @ViewBuilder tail: () -> Tail = { EmptyView() }
    ) {
        self.title = title
        self.look = look
        self.kicker = kicker
        self.back = back
        self.emblem = emblem
        self.width = width
        self.content = content()
        self.tail = tail()
    }

    public var body: some View {
        #if os(macOS)
        if let foot { FootLeaf(foot: foot, content: content, tail: tail) } else { headed }
        #else
        content
            .rises(when: isRising)
            .environment(\.pageName, look == .page ? title : nil)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .onPreferenceChange(LiftKey.self) { lifted = $0 }
            .task {
                try? await Task.sleep(for: .milliseconds(300))
                isSettled = true
            }
            .topBar { if case .view(let isShown) = look { floating(isShown) } else { bar } }
            // 글자판의 둥근 모서리 뒤까지 깔아야 흰 창이 비치지 않는다
            .background { ground.ignoresSafeArea() }
            .toolbarVisibility(.hidden, for: .navigationBar)
            .background { SwipeBack() }
        #endif
    }

    #if os(macOS)
    @Environment(\.leafFoot) private var foot

    private var headed: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .topBar { HeadBar(title, kicker: kicker, lead: leave.map { leave in .back { leave() } }) { tail }.frame(maxWidth: width + Space.medium * 2) }
    }
    #endif

    #if os(iOS)
    @Environment(\.ground) private var ground

    private func floating(_ isShown: Bool) -> some View {
        HStack(spacing: 10) {
            if let leave { GlassButton(.back, say("뒤로")) { leave() } }
            VStack(spacing: 1) {
                Text(title).type(.value, .semibold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                if let kicker { Text(kicker).type(.tag, .medium).foregroundStyle(Tone.muted) }
            }
            .lineLimit(1)
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity, minHeight: 44)
            .glass(Capsule())
            tail
        }
        .padding(.horizontal, 12)
        .padding(.top, 8)
        .background {
            LinearGradient(colors: [ground, ground.opacity(0.9), ground.opacity(0)], startPoint: .top, endPoint: .bottom)
                .padding(.bottom, -18).ignoresSafeArea(edges: .top).allowsHitTesting(false)
                .opacity(ground == .black ? 0 : 1)
        }
        .opacity(isShown ? 1 : 0)
        .offset(y: isShown ? 0 : -12)
        .animation(.easeOut(duration: 0.22), value: isShown)
        .dynamicTypeSize(...(.xLarge))
    }

    @ViewBuilder private var bar: some View {
        let isSide = look == .side
        HeadBar(
            title, kicker: isSide ? kicker : nil, emblem: emblem, shown: isNamed,
            band: look == .bare ? .clear : isSide || lifted == true ? .veil : lifted == nil ? .solid : .clear, lead: lead
        ) {
            if isSide { tail.bareButtons() } else { tail }
        }
        .dynamicTypeSize(...(isSide ? .xLarge : .accessibility1))
    }

    /// 위 막대에 이름을 보이나. 큰 이름을 그리는 화면은 그것이 지나간 뒤에만 보인다.
    private var isNamed: Bool {
        switch look {
        case .side, .plain: true
        case .page: lifted ?? isSettled
        case .own: lifted == true
        case .bare, .view: false
        }
    }

    private var lead: HeadLead? {
        if let leave { .back(back) { leave() } } else { openDrawer.map { open in .menu { open() } } }
    }
    #endif
}

/// 내용의 첫머리에 놓이는 큰 이름. 결과, 일, 메모처럼 그 화면이 다루는 것 하나의 이름이다.
public struct BigName: View {
    private let title: String
    private let kicker: String?

    public init(_ title: String, kicker: String? = nil) {
        self.title = title
        self.kicker = kicker
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: pick(6, 10)) {
            if let kicker { Text(kicker).type(.sub).foregroundStyle(Tone.faint) }
            Text(title).type(pick(.title, .big)).foregroundStyle(Tone.strong).lineLimit(4).accessibilityAddTraits(.isHeader)
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, pick(0, kicker == nil ? 6 : -4))
        .padding(.bottom, Space.large + pick(0, kicker == nil ? 0 : 6))
    }
}

/// 위 막대의 단추.
public struct BarButton: View {
    private let icon: Icon
    private let words: String
    private let keys: String?
    private let action: () -> Void

    public init(_ icon: Icon, _ words: String, keys: String? = nil, action: @escaping () -> Void) {
        self.icon = icon
        self.words = words
        self.keys = keys
        self.action = action
    }

    public var body: some View { GlassButton(icon, words, keys: keys, action: action) }
}

/// 위 막대의 글 단추.
struct BarWord: View {
    private let words: String
    private let action: () -> Void

    init(_ words: String, action: @escaping () -> Void) {
        self.words = words
        self.action = action
    }

    var body: some View { WordButton(words, step: .value, tone: pick(Tone.muted, Tone.strong), action: action).padding(.horizontal, pick(0, 8)) }
}

/// 위아래로 구르는 내용. 넓은 창에서도 읽기 좋은 너비를 넘지 않는다.
public struct Column<Content: View>: View {
    private let width: CGFloat
    private let gap: CGFloat
    private let content: Content
    @Environment(\.pageName) private var name
    @Environment(\.isOverTabs) private var isOverTabs

    public init(width: CGFloat = Extent.home, gap: CGFloat = 0, @ViewBuilder content: () -> Content) {
        self.width = width
        self.gap = gap
        self.content = content()
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let name { PageName(name) }
                LazyVStack(alignment: .leading, spacing: gap) { content }
            }
            .frame(maxWidth: width)
            .padding(.horizontal, Space.side)
            .padding(.top, name == nil ? Space.medium : 0)
            .padding(.bottom, pick(Space.medium, isOverTabs ? 52 : 40))
            .frame(maxWidth: .infinity)
        }
        .livelyScroll()
        .lifts()
    }
}

/// 화면의 큰 이름. 구르는 내용의 첫 줄이라 함께 올라간다.
struct PageName: View {
    private let name: String
    private let gap: CGFloat

    /// gap 은 이름 아래. 묶음이 제 위쪽을 스스로 비우는 화면(설정)은 0.
    init(_ name: String, gap: CGFloat = 22) {
        self.name = name
        self.gap = gap
    }

    var body: some View {
        Text(name)
            .type(.page)
            .foregroundStyle(Tone.strong)
            .accessibilityAddTraits(.isHeader)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, 6)
            .padding(.bottom, gap)
    }
}

extension EnvironmentValues {
    /// 구르는 내용이 첫머리에 그릴 이름. `Leaf` 가 넣고 `Column` 과 `Lines` 가 그린다.
    @Entry var pageName: String?
}

public extension EnvironmentValues {
    /// 이 화면의 글이 떠오르며 나온다. 아래 칸이 있는 화면은 구르는 것에 `rises()` 를 붙인다. 그 칸은 떠오르지 않는다.
    @Entry var isRising = false
}

public extension View {
    /// 밀려 들어오는 동안 글이 아래에서 떠오르며 또렷해진다. 화면마다 한 번.
    func rises(when isRising: Bool = true) -> some View { modifier(Rises(isRising: isRising)) }
}

private struct Rises: ViewModifier {
    let isRising: Bool
    @State private var isUp = false
    @Environment(\.accessibilityReduceMotion) private var isCalm

    func body(content: Content) -> some View {
        let isLow = isRising && !isMac && !isCalm && !isUp
        content
            .opacity(isLow ? 0 : 1)
            .offset(y: isLow ? 18 : 0)
            .onAppear { withAnimation(.spring(response: 0.55, dampingFraction: 0.8).delay(0.05)) { isUp = true } }
    }
}

extension View {
    /// 구르는 것에 붙이면 큰 이름이 지나간 만큼 올라갔는지를 바깥의 `Leaf` 에 알린다.
    func lifts() -> some View { modifier(Lifts()) }
}

private struct Lifts: ViewModifier {
    @State private var isLifted = false

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 40 } action: { isLifted = $1 }
            .preference(key: LiftKey.self, value: isLifted)
    }
}

private nonisolated struct LiftKey: PreferenceKey {
    static var defaultValue: Bool? { nil }
    static func reduce(value: inout Bool?, nextValue: () -> Bool?) { value = value ?? nextValue() }
}

#if os(iOS)
/// 시스템의 위 막대를 감추면 왼쪽 끝에서 밀어 돌아가는 손짓도 함께 꺼진다. 다시 켠다.
struct SwipeBack: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Holder { Holder() }
    func updateUIViewController(_ holder: Holder, context: Context) {}

    final class Holder: UIViewController {
        override func viewWillAppear(_ animated: Bool) {
            super.viewWillAppear(animated)
            navigationController?.interactivePopGestureRecognizer?.delegate = Judge.one
        }
    }

    private final class Judge: NSObject, UIGestureRecognizerDelegate {
        static let one = Judge()

        func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
            guard let stack = gesture.view?.next as? UINavigationController else { return false }
            return stack.viewControllers.count > 1 && stack.transitionCoordinator == nil
        }
    }
}
#endif
