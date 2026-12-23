import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 아래 탭 넷과 오른쪽에서 밀려 들어오는 화면. 폭이 넓으면(펼친 아이폰, 큰 아이폰의 가로) 목록과 화면을 나란히 놓는다.
/// 두 모습이 같은 `paths` 를 보므로 접거나 펼쳐도 보던 데서 이어진다.
struct PhoneTabs: View {
    private let plop: Plop
    private let links: Links
    private let isTour: Bool
    @Binding private var knock: Knock?
    @State private var paths: Paths
    @State private var art = TabArt()
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.accessibilityReduceMotion) private var isCalm

    init(plop: Plop, links: Links, isTour: Bool, knock: Binding<Knock?>) {
        (self.plop, self.links, self.isTour) = (plop, links, isTour)
        _knock = knock
        _paths = State(initialValue: Paths(Paired.place, keeping: Paired.isReal && !isTour ? .standard : nil, of: plop.id))
    }

    var body: some View {
        TabView(selection: Binding { paths.tab } set: { pick($0) }) {
            ForEach(Paths.Tab.allCases) { tab in
                Tab(value: tab) { screen(tab).environment(\.horizontalSizeClass, width) } label: { TabFace(tab: tab, isChosen: paths.tab == tab, art: art) }
                    .badge(tab == .home ? plop.work.turns.count : 0)
            }
        }
        // 넓은 폭에서 시스템은 탭을 위로 올려 왼쪽 칸의 단추를 덮는다. 탭은 늘 아래에 두고 속만 넓은 폭으로 그린다
        .environment(\.horizontalSizeClass, .compact)
        .tint(Tone.strong)
        .feel(paths.tab)
        .furnished(by: plop)
        .environment(\.phoneHand, PhoneHand { [plop] in await Hand(plop: plop).run($0, $1) })
        .environment(\.go, Go { paths.go($0) })
        .onChange(of: knock, initial: true) { answer() }
    }

    private func pick(_ tab: Paths.Tab) {
        if tab == .home, !isCalm { art.spin() }
        guard tab == paths.tab else { return paths.tab = tab }
        // 보던 탭을 다시 누르면 첫 화면으로, 첫 화면이면 맨 위로
        if paths[tab].isEmpty { UIWindow.climb() } else { paths[tab] = [] }
    }

    @ViewBuilder private func screen(_ tab: Paths.Tab) -> some View {
        if width == .regular {
            WideTab(tab: tab, paths: paths) { noted($0) }
        } else {
            NavigationStack(path: $paths[tab]) {
                TabRoom { noted(tab.place) }.navigationDestination(for: Place.self) { place in
                    noted(place)
                        .toolbarVisibility(.hidden, for: .tabBar)
                        .environment(\.leave, Leave { paths.back() })
                }
            }
        }
    }

    /// 가리지 않고 내용을 그만큼 내린다.
    private func noted(_ place: Place) -> AnyView {
        // 잇는 화면은 이어진 모습을 스스로 말한다
        place == .pair
            ? AnyView(PlaceView(place))
            : AnyView(PlaceView(place).safeAreaInset(edge: .top, spacing: 0) { TopNote(links: links, isTour: isTour) })
    }

    private func answer() {
        guard let new = knock else { return }
        knock = nil
        switch new {
        case .place(let place): paths.go(place)
        case .pair, .torn: paths.go(.pair)
        case .write(let text):
            paths.go(.home)
            let pen = plop.pens[.home]
            if !text.isEmpty { pen.put(text) }
            pen.isTyping = true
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

/// 탭의 첫 화면. 밀려 들어온 화면이 탭을 감춘 사이에도 탭의 자리를 비워 둔다. 시스템은 다 돌아온 뒤에야 탭을 다시 내놓아서,
/// 비워 두지 않으면 돌아올 때마다 쓰는 칸이 바닥에 내려앉아 있다가 튀어 오른다.
private struct TabRoom<Content: View>: View {
    /// 탭이 보일 때의 아래 자리. 폭이 달라지면(돌리거나 접으면) 다시 잰다.
    @State private var full: CGFloat = 0
    @ViewBuilder let content: Content

    /// 이보다 크면 글자판이 올라온 것이다.
    private static var most: CGFloat { 150 }

    var body: some View {
        GeometryReader { space in
            let room = space.safeAreaInsets.bottom
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .safeAreaPadding(.bottom, max(0, full - room))
                .onChange(of: room, initial: true) { if room < Self.most { full = max(full, room) } }
                .onChange(of: space.size.width) { full = room < Self.most ? room : 0 }
        }
    }
}

/// 위에 잠깐 뜨는 것: 막 이은 컴퓨터, 둘러보는 중, 이어지지 않음.
private struct TopNote: View {
    let links: Links
    let isTour: Bool
    @Environment(Pairer.self) private var pairer
    @Environment(\.go) private var go

    var body: some View {
        ZStack {
            if let name = pairer.joined {
                pill { Glyph(.check, 13, .semibold); Text(say("‘\(name)’에 이었어요")) }
                    .task {
                        try? await Task.sleep(for: .seconds(2.5))
                        pairer.joined = nil
                    }
            } else if isTour {
                pill {
                    Text(say("둘러보는 중이에요"))
                    GlassButton(say("잇기"), size: .small) { go(.pair) }
                }
            } else {
                LinkNote(links)
            }
        }
        .animation(Move.small, value: pairer.joined)
    }

    private func pill(@ViewBuilder _ content: () -> some View) -> some View {
        HStack(spacing: Space.small) { content() }
            .type(.sub, .medium)
            .foregroundStyle(Tone.text)
            .padding(.leading, Space.large)
            .padding(.trailing, isTour && pairer.joined == nil ? Space.small : Space.large)
            .frame(minHeight: 40)
            .glass(Capsule())
            .padding(.vertical, Space.small)
            .transition(.opacity.combined(with: .offset(y: -8)))
    }
}

private extension UIWindow {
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
