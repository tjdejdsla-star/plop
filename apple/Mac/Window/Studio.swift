import PlopDesign
import PlopScreens
import SwiftUI

/// 창 하나가 지금 보여 주는 것: 왼쪽 메뉴, 목록, 하던 일, 살펴보기. 온 길을 기억해 앞뒤로 오간다.
@Observable final class Studio {
    enum Menu: String, CaseIterable, Identifiable {
        case home, bench, turns, memos, made, auto, record, help, settings
        var id: Self { self }
    }

    struct Scene: Equatable {
        var menu = Menu.home
        /// 왼쪽 목록 칸. 목록이 없는 화면(홈, 만든 것, 설정)이면 nil.
        var list: Place?
        /// 하던 일. 아직 고른 것이 없으면 nil 이고, 목록이 자리를 다 쓴다.
        var main: Place?
    }

    private(set) var scene: Scene
    let tabs: Tabs
    let aside: Aside
    /// 왼쪽 목록을 펴 두었나.
    private(set) var isListOn: Bool
    /// ⌘K 판이 떠 있나.
    var isFinding = false
    /// 창의 너비. 무엇을 나란히 놓을지 정한다.
    var width: CGFloat = 1240
    /// 스레드 하나만 보는 창.
    let isSolo: Bool

    private var past: [Scene] = []
    private var ahead: [Scene] = []
    /// 메뉴마다 보던 자리.
    @ObservationIgnored private var left: [Menu: Scene] = [:]
    @ObservationIgnored private let kept: UserDefaults?

    /// `kept` 를 주면 탭과 보던 자리가 다음에 켤 때도 남는다. `place` 가 있으면 그 화면부터 연다.
    init(_ place: Place? = nil, kept: UserDefaults? = nil) {
        let old = kept.flatMap(Kept.init)
        self.kept = kept
        isSolo = false
        tabs = Tabs(old?.tabs ?? [])
        aside = Aside(isOn: old?.isAsideOn ?? true)
        isListOn = old?.isListOn ?? true
        scene = old?.scene ?? Self.first(of: .home)
        if let place { go(place) } else if let id = scene.main?.thread { tabs.open(id) }
        past = []
    }

    /// 스레드 하나만의 창.
    init(solo thread: Int) {
        kept = nil
        isSolo = true
        tabs = Tabs()
        aside = Aside(isOn: false)
        isListOn = false
        scene = Scene(menu: .bench, main: .thread(thread))
    }

    var canGoBack: Bool { !past.isEmpty }
    var canGoAhead: Bool { !ahead.isEmpty }
    var thread: Int? { scene.main?.thread }

    // MARK: 가기

    /// 어디서 부르든 여기로 온다. 결과와 파일처럼 곁에 두고 볼 것은 살펴보기 칸에, 나머지는 하던 일 자리에 연다.
    func go(_ place: Place) {
        switch place {
        case .search: isFinding = true
        case .settings(nil, _): show(Self.first(of: .settings))
        case _ where place.isBeside: aside.open(place, thread, isDeeper: false)
        default: if let menu = Menu(listing: place) { list(place, menu) } else { open(place) }
        }
    }

    /// 목록에서 고른 것은 곁에 둘 것이라도 하던 일 자리에 연다.
    func goFromList(_ place: Place) {
        if place.isBeside { show(Scene(menu: scene.menu, list: scene.list, main: place)) } else { go(place) }
    }

    /// 살펴보기 안에서 더 들어간다.
    func goFromAside(_ place: Place) {
        if place.isBeside { aside.open(place, thread, isDeeper: true) } else { go(place) }
    }

    /// 다른 메뉴로 가면 보던 자리로. 이미 그 메뉴면 그 첫 모습으로 돌아가고, 접어 둔 목록은 편다.
    func pick(_ menu: Menu) {
        if menu == scene.menu {
            if scene.list != nil { isListOn = true }
            show(Self.first(of: menu))
        } else {
            show(left[menu] ?? resting(menu))
        }
    }

    func back() { if let last = past.popLast() { ahead.append(scene); land(last) } }
    func forward() { if let next = ahead.popLast() { past.append(scene); land(next) } }

    /// 목록만 바꾸고 하던 일은 그대로 둔다. 이미 그 목록이면 하던 일을 치운다.
    private func list(_ place: Place, _ menu: Menu) {
        var new = Self.first(of: menu)
        if new.list != nil {
            new.list = place
            if menu == scene.menu, scene.list != place { new.main = scene.main }
        }
        show(new)
    }

    private func open(_ place: Place) {
        var new = Scene(menu: Menu(opening: place) ?? scene.menu, main: place)
        // 내 차례와 기록에서 연 스레드는 그 목록 곁에 둔다
        if place.thread != nil, [.turns, .record].contains(scene.menu) { new.menu = scene.menu }
        new.list = new.menu == scene.menu ? scene.list : Self.first(of: new.menu).list
        if let id = place.thread { tabs.open(id) }
        show(new)
    }

    private func show(_ new: Scene) {
        guard new != scene else { return }
        // 새 스레드 화면은 스레드가 되고 나면 돌아갈 데가 아니다
        if case .newThread = scene.main, new.main?.thread != nil {} else { past.append(scene) }
        if past.count > 50 { past.removeFirst() }
        ahead = []
        land(new)
    }

    private func land(_ new: Scene) {
        if new.main != scene.main { aside.close(nil) }
        left[scene.menu] = scene
        scene = new
        if let id = new.main?.thread { tabs.open(id) }
        keep()
    }

    // MARK: 탭

    func close(tab id: Int) {
        let next = tabs.close(id)
        if thread == id { land(Scene(menu: scene.menu, list: scene.list, main: next.map { .thread($0) })) }
        keep()
    }

    /// 여럿을 닫는다. 보고 있던 것까지 닫히면 남긴 탭을 보인다.
    func close(_ ids: [Int], keeping id: Int) {
        tabs.close(ids)
        if let thread, !tabs.all.contains(where: { $0.id == thread }) { go(.thread(id)) }
        keep()
    }

    /// 보고 있던 스레드가 지워졌다. 옆의 탭을 보인다.
    func skip(among rows: [Int]) {
        let ids = tabs.all.map(\.id)
        let at = thread.flatMap(ids.firstIndex) ?? 0
        let next = ids.indices.sorted { abs($0 - at) < abs($1 - at) }.map { ids[$0] }.first { rows.contains($0) }
        land(Scene(menu: scene.menu, list: scene.list, main: next.map { .thread($0) }))
    }

    func reopen() { if let id = tabs.reopen() { go(.thread(id)) } }

    // MARK: 칸

    /// 목록을 접고 편다. 좁아서 숨은 것이면 목록과 하던 일을 오간다.
    func flipList(isTight: Bool) {
        if isTight {
            leaveMain()
        } else if scene.main != nil {
            isListOn.toggle()
            keep()
        } else if past.last?.menu == scene.menu {
            back()
        }
    }

    /// 하던 일을 치우고 목록만.
    func leaveMain() { show(Scene(menu: scene.menu, list: scene.list)) }
    /// 보관함처럼 목록에서 갈라진 목록을 떠난다.
    func leaveList() { show(Scene(menu: scene.menu, list: Self.first(of: scene.menu).list, main: scene.main)) }

    func keep() {
        guard let kept else { return }
        Kept(tabs: tabs.all, scene: scene, isListOn: isListOn, isAsideOn: aside.isOn).write(to: kept)
    }

    /// 그 메뉴를 처음 열었을 때. 작업실이면 보던 스레드를 곁에 편다.
    private func resting(_ menu: Menu) -> Scene {
        var first = Self.first(of: menu)
        if menu == .bench { first.main = tabs.last.map { .thread($0) } }
        return first
    }

    static func first(of menu: Menu) -> Scene {
        switch menu {
        case .home: Scene(menu: .home, main: .home)
        case .bench: Scene(menu: .bench, list: .bench)
        case .turns: Scene(menu: .turns, list: .turns)
        case .memos: Scene(menu: .memos, list: .memos)
        case .made: Scene(menu: .made, main: .made)
        case .auto: Scene(menu: .auto, list: .auto(.bookings))
        case .record: Scene(menu: .record, list: .record)
        case .help: Scene(menu: .help, main: .help)
        case .settings: Scene(menu: .settings, main: .settings(.ai))
        }
    }
}

extension Studio.Menu {
    /// 그 메뉴의 목록 칸에 놓이는 화면.
    init?(listing place: Place) {
        switch place {
        case .home: self = .home
        case .bench, .projects, .archive: self = .bench
        case .turns: self = .turns
        case .memos, .tips: self = .memos
        case .made: self = .made
        case .auto: self = .auto
        case .record: self = .record
        case .help: self = .help
        default: return nil
        }
    }

    /// 하던 일 자리에 열릴 때 곁에 둘 메뉴. nil 이면 지금 메뉴 그대로.
    init?(opening place: Place) {
        switch place {
        case .thread, .newThread, .room: self = .bench
        case .memo: self = .memos
        case .booking, .plan, .addon: self = .auto
        case .settings, .trash, .pair: self = .settings
        default: return nil
        }
    }
}

extension Place {
    /// 하던 일을 덮지 않고 곁에 두고 볼 것.
    var isBeside: Bool {
        switch self {
        case .result, .changes, .clash, .pull, .branch, .show, .folder, .page, .terminal, .job: true
        default: false
        }
    }
}
