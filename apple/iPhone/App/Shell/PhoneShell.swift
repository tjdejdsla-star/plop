import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 앱의 틀. 첫 화면 넷이 옆으로 나란히 있고, 거기서 연 화면은 모두 오른쪽에서 밀려 들어와 아래 탭까지 덮는다.
/// 폭이 넓으면(펼친 아이폰, 큰 아이폰의 가로) 목록과 화면을 나란히 놓는다. 두 모습이 같은 `paths` 를 보므로 접거나 펼쳐도 보던 데서 이어진다.
struct PhoneShell: View {
    private let plop: Plop
    private let links: Links
    private let isTour: Bool
    @Binding private var knock: Knock?
    @State private var paths: Paths
    @State private var slide = Slide()
    @State private var drawer = Drawer(isOpen: Paired.isDrawerOpen)
    @Environment(Computers.self) private var computers
    @Environment(Pairer.self) private var pairer
    @Environment(\.horizontalSizeClass) private var width

    init(plop: Plop, links: Links, isTour: Bool, knock: Binding<Knock?>) {
        (self.plop, self.links, self.isTour) = (plop, links, isTour)
        _knock = knock
        _paths = State(initialValue: Paths(Paired.place, keeping: Paired.isReal && !isTour ? .standard : nil, of: plop.id))
    }

    var body: some View {
        GeometryReader { space in
            // 아래 탭은 바닥의 둥근 띠에 조금 걸쳐 앉는다
            let floor = max(8, space.safeAreaInsets.bottom - 14), safe = space.safeAreaInsets.bottom
            if width == .regular { wide(floor: floor, safe: safe) } else { stack(floor: floor, safe: safe) }
        }
        .overlay { if !isTour { MacMissing() } }
        .overlay(alignment: .top) { JoinedNote() }
        .tellsHappenings()
        .tellsNews()
        .furnished(by: plop)
        // 작은 판과 글 속의 링크도 화면을 옮긴다. 판은 furnished 가 띄우니 손은 그 바깥에서 준다
        .modifier(hand)
        .feel(paths.step)
        .onChange(of: isCovered, initial: true) { slide.isCovered = isCovered }
        .onChange(of: drawer.isAway) { if drawer.isAway { UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil) } }
        .onChange(of: knock, initial: true) { answer() }
    }

    private var isCovered: Bool { drawer.isAway || (width != .regular && !paths[paths.tab].isEmpty) }

    private func wide(floor: CGFloat, safe: CGFloat) -> some View {
        under(floor: floor, safe: safe) {
            WideTab(root: paths.extra ?? paths.tab.place, paths: paths)
                .environment(\.openDrawer, opener)
                .id(paths.extra ?? paths.tab.place)
                .safeAreaPadding(.bottom, TabStrip.height + floor - safe)
        }
    }

    private func stack(floor: CGFloat, safe: CGFloat) -> some View {
        NavigationStack(path: $paths[paths.tab]) {
            under(floor: floor, safe: safe) {
                Pager(chosen: paths.tab, room: TabStrip.height + floor - safe, slide: slide, isStowed: paths.extra != nil, pick: pick) { tab in
                    // 옆 장은 따로 그려지는 화면이라 바깥에서 준 것이 닿지 않는다. 같은 것을 다시 쥐여 준다
                    AnyView(
                        TabPage(tab: tab, slide: slide) { PlaceView(tab.place) }
                            .environment(\.openDrawer, opener)
                            .environment(\.isOverTabs, true)
                            .environment(\.screenFoot, safe)
                            .furnished(by: plop)
                            .modifier(hand)
                            .environment(computers).environment(links).environment(pairer)
                    )
                }
                .ignoresSafeArea()
                StillBar(slide: slide, room: TabStrip.height + floor - safe) { plop.pens[.home].isTyping = true }
                if let extra = paths.extra {
                    PlaceView(extra)
                        .environment(\.openDrawer, opener)
                        .safeAreaPadding(.bottom, TabStrip.height + floor - safe)
                        .background(Tone.page)
                }
            }
            // 글자판의 둥근 모서리 뒤까지 깔아야 흰 창이 비치지 않는다
            .background { Tone.page.ignoresSafeArea() }
            .toolbarVisibility(.hidden, for: .navigationBar)
            .navigationDestination(for: Place.self) { place in
                PlaceView(place).environment(\.leave, Leave { paths.back() })
            }
        }
    }

    /// 첫 화면들과 아래 탭, 그 위의 서랍.
    private func under(floor: CGFloat, safe: CGFloat, @ViewBuilder _ content: () -> some View) -> some View {
        ZStack(alignment: .bottom) {
            ZStack(alignment: .bottom) {
                content().environment(\.isOverTabs, true)
                TabStrip(chosen: paths.extra == nil ? paths.tab : nil, slide: slide, pick: pick).padding(.bottom, floor - safe)
            }
            .allowsHitTesting(!drawer.isAway)
            .accessibilityHidden(drawer.isOpen)
            DrawerLayer(drawer: drawer)
        }
        .gesture(DrawerPan(drawer: drawer))
    }

    private var hand: Hold { Hold(plop: plop, paths: paths, drawer: drawer, isTour: isTour, isWide: width == .regular) }
    private var opener: OpenDrawer { OpenDrawer { drawer.open() } }

    private func pick(_ tab: Paths.Tab) {
        if paths.extra != nil { return paths.stand(tab.place) }
        // 보던 탭을 다시 누르면 첫 화면으로, 첫 화면이면 맨 위로
        guard tab != paths.tab else { return paths[tab].isEmpty ? UIWindow.climb() : (paths[tab] = []) }
        if width != .regular { paths[tab] = [] }
        paths.tab = tab
    }

    private func answer() {
        guard let new = knock else { return }
        knock = nil
        drawer.close()
        switch new {
        case .place(let place):
            paths.land(place)
            // 뒤로 가면 다른 스레드도 보이게 서랍을 밑에 열어 둔다
            if width != .regular, case .thread(let id, _) = place {
                drawer.settle()
                lead(to: id)
            }
        case .pair, .torn: paths.go(.pair)
        case .write(let text):
            paths.go(.home)
            let pen = plop.pens[.home]
            if !text.isEmpty { pen.put(text) }
            pen.isTyping = true
        }
    }

    /// 밑에 열어 둔 서랍에서 그 스레드의 프로젝트를 펼쳐 둔다.
    private func lead(to thread: Int) {
        let cards = plop.projects.cards
        Task {
            if cards.value == nil { await cards.reload() }
            drawer.lead = cards.value?.first { $0.threads.contains { $0.id == thread } }?.name
        }
    }
}

extension Paths.Tab {
    /// 그 탭의 첫 화면.
    var place: Place {
        switch self {
        case .home: .home
        case .memos: .memos
        case .bench: .bench
        case .projects: .projects
        }
    }

    var name: String {
        switch self {
        case .home: "plop"
        case .memos: say("메모")
        case .bench: say("작업실")
        case .projects: say("프로젝트")
        }
    }

    var icon: Icon {
        switch self {
        case .home: .plop
        case .memos: .memo
        case .bench: .work
        case .projects: .project
        }
    }
}

/// 화면들이 바깥에 일을 맡기는 손.
private struct Hold: ViewModifier {
    let plop: Plop
    let paths: Paths
    let drawer: Drawer
    let isTour: Bool
    let isWide: Bool

    func body(content: Content) -> some View {
        content
            .environment(\.phoneHand, PhoneHand { [plop] in await Hand(plop: plop).run($0, $1) })
            .environment(\.isTour, isTour)
            .environment(\.stand, Go { place in drawer.close { paths.stand(place) } })
            .environment(\.entered, paths.entered)
            .environment(\.go, Go { place in
                if drawer.isOpen, !isWide, case .settings = place { return UIWindow.unveil { paths.go(place) } }
                paths.go(place)
                // 밀려 들어온 화면은 서랍까지 덮는다. 첫 화면으로 갔거나 옆에 펼쳐질 때만 비킨다
                if drawer.isOpen, isWide || paths[paths.tab].isEmpty { drawer.close() }
            })
    }
}

/// 첫 화면 하나. 옆으로 비켜나 있거나 다른 화면에 덮인 동안은 물방울이 쉰다.
private struct TabPage<Content: View>: View {
    let tab: Paths.Tab
    let slide: Slide
    @ViewBuilder let content: Content

    var body: some View {
        content
            .environment(\.isAside, slide.isAside(tab))
            .environment(\.isElsewhere, slide.isElsewhere(tab))
            .environment(\.isParting, slide.isParting(tab))
            .environment(\.barStand, slide.stands[tab])
    }
}

/// 막 이은 컴퓨터의 이름을 위에 잠깐 띄운다.
private struct JoinedNote: View {
    @Environment(Pairer.self) private var pairer

    var body: some View {
        ZStack {
            if let name = pairer.joined {
                HStack(spacing: Space.small) {
                    Glyph(.check, 13, .semibold)
                    Text(say("‘\(name)’에 이었어요"))
                }
                .type(.sub, .medium)
                .foregroundStyle(Tone.text)
                .padding(.horizontal, Space.large)
                .frame(minHeight: 40)
                .glass(Capsule())
                .padding(.vertical, Space.small)
                .transition(.opacity.combined(with: .offset(y: -8)))
                .task {
                    try? await Task.sleep(for: .seconds(2.5))
                    pairer.joined = nil
                }
            }
        }
        .animation(Move.small, value: pairer.joined)
    }
}

private extension UIWindow {
    /// 서랍에서 고른 설정은 밀려 들어오지 않는다. 제자리에 놓이고, 그 위를 덮고 있던 서랍의 모습이 걷힌다.
    /// 서랍은 밑에 열린 채로 남아, 뒤로 가면 거기로 돌아온다.
    static func unveil(_ act: () -> Void) {
        let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
        guard let window, !UIAccessibility.isReduceMotionEnabled, let veil = window.snapshotView(afterScreenUpdates: false) else { return act() }
        // 걷히는 동안에도 밑의 새 화면은 바로 눌린다
        veil.isUserInteractionEnabled = false
        window.addSubview(veil)
        var still = Transaction()
        still.disablesAnimations = true
        withTransaction(still, act)
        UIView.animate(springDuration: 0.32, bounce: 0, delay: 0.05) {
            veil.alpha = 0
            veil.transform = CGAffineTransform(translationX: -min(130, window.bounds.width * 0.31), y: 0)
        } completion: { _ in veil.removeFromSuperview() }
    }

    /// 보이는 화면의 맨 위로. 화면마다 구르는 것을 따로 알릴 필요가 없게 시스템의 것을 찾아 굴린다.
    static func climb() {
        let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
        guard let view = window?.tallest() else { return }
        view.setContentOffset(CGPoint(x: view.contentOffset.x, y: -view.adjustedContentInset.top), animated: true)
    }
}

private extension UIView {
    /// 화면에 보이면서 위아래로 구를 수 있는 것 가운데 가장 큰 것.
    func tallest() -> UIScrollView? {
        guard !isHidden, alpha > 0.01, let window = window ?? self as? UIWindow else { return nil }
        let mine = (self as? UIScrollView).flatMap { view in
            view.contentSize.height > view.bounds.height && window.bounds.contains(CGPoint(x: view.convert(view.bounds, to: window).midX, y: window.bounds.midY)) ? view : nil
        }
        return ([mine] + subviews.map { $0.tallest() }).compactMap(\.self).max { $0.bounds.height < $1.bounds.height }
    }
}
