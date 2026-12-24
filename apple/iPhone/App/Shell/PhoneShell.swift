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
            let floor = max(8, space.safeAreaInsets.bottom - 14)
            ZStack(alignment: .bottom) {
                if width == .regular {
                    WideTab(tab: paths.tab, paths: paths) { noted($0) }
                        .id(paths.tab)
                        .safeAreaPadding(.bottom, TabStrip.height + floor - space.safeAreaInsets.bottom)
                    strip.padding(.bottom, floor - space.safeAreaInsets.bottom)
                } else {
                    stack(floor: floor, safe: space.safeAreaInsets.bottom)
                }
            }
        }
        .modifier(hand)
        .furnished(by: plop)
        .feel(paths.tab)
        .onChange(of: knock, initial: true) { answer() }
    }

    private func stack(floor: CGFloat, safe: CGFloat) -> some View {
        NavigationStack(path: $paths[paths.tab]) {
            ZStack(alignment: .bottom) {
                Pager(chosen: paths.tab, room: TabStrip.height + floor - safe, slide: slide, pick: pick) { tab in
                    // 옆 장은 따로 그려지는 화면이라 바깥에서 준 것이 닿지 않는다. 같은 것을 다시 쥐여 준다
                    AnyView(
                        TabPage(tab: tab, slide: slide) { noted(tab.place) }
                            .modifier(hand)
                            .furnished(by: plop)
                            .environment(computers).environment(links).environment(pairer)
                    )
                }
                .ignoresSafeArea()
                strip.padding(.bottom, floor - safe)
            }
            .background(Tone.page)
            .toolbarVisibility(.hidden, for: .navigationBar)
            .navigationDestination(for: Place.self) { place in
                noted(place).environment(\.leave, Leave { paths.back() })
            }
        }
        .onChange(of: paths[paths.tab].isEmpty, initial: true) { slide.isCovered = !paths[paths.tab].isEmpty }
    }

    private var strip: some View { TabStrip(chosen: paths.tab, slide: slide, pick: pick) }

    private var hand: Hold { Hold(plop: plop, paths: paths) }

    private func pick(_ tab: Paths.Tab) {
        // 보던 탭을 다시 누르면 첫 화면으로, 첫 화면이면 맨 위로
        guard tab != paths.tab else { return paths[tab].isEmpty ? UIWindow.climb() : (paths[tab] = []) }
        if width != .regular { paths[tab] = [] }
        paths.tab = tab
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

/// 화면들이 바깥에 일을 맡기는 손.
private struct Hold: ViewModifier {
    let plop: Plop
    let paths: Paths

    func body(content: Content) -> some View {
        content
            .environment(\.phoneHand, PhoneHand { [plop] in await Hand(plop: plop).run($0, $1) })
            .environment(\.go, Go { paths.go($0) })
    }
}

/// 첫 화면 하나. 옆으로 비켜나 있거나 다른 화면에 덮인 동안은 물방울이 쉰다.
private struct TabPage<Content: View>: View {
    let tab: Paths.Tab
    let slide: Slide
    @ViewBuilder let content: Content

    var body: some View { content.environment(\.isAside, slide.isAside(tab)) }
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
