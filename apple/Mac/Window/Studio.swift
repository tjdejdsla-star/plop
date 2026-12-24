import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창 하나가 지금 보여 주는 것: 왼쪽 메뉴, 목록, 하던 일, 살펴보기, 그 위에 뜬 창. 온 길을 기억해 앞뒤로 오간다.
@Observable final class Studio {
    enum Menu: String, CaseIterable, Identifiable {
        case home, bench, turns, memos, made, auto, record
        var id: Self { self }

        /// 목록만 바뀌고 하던 스레드와 방은 곁에 그대로 있는 메뉴.
        var keepsDesk: Bool { [.bench, .turns, .record].contains(self) }
    }

    struct Scene: Equatable {
        var menu = Menu.home
        /// 왼쪽 목록 칸. 홈이면 nil.
        var list: Place?
        /// 하던 일. 아직 고른 것이 없으면 nil.
        var main: Place?
    }

    /// 창 위에 뜨는 것.
    enum Over: Hashable {
        case find, keys, project, late
        /// 좁은 창에서 나란히 놓지 못한 살펴보기.
        case aside
        /// 쓰는 말을 어느 스레드들에 보낼지. isNew 면 새 스레드부터 적는다.
        case scope(String, isNew: Bool)
        /// 방에서 맡긴 요청 하나.
        case receipt(Int, in: String)
        /// 그 프로젝트의 메모.
        case note(String)
        /// 쓰던 말을 넓은 칸에서, 또는 보내기 전에 한눈에.
        case wide(Target), look(Target)
        /// 작업 폴더의 파일 하나를 고친다. isInside 면 살펴보기 창에서 온 것이라 거기로 돌아간다.
        case edit(String, in: String, isInside: Bool)
        /// 설정과 도움말, 휴지통. 하던 일은 그 아래에 그대로 있다.
        case settings(Place)
    }

    private(set) var scene: Scene
    var over: Over?
    let tabs: Tabs
    let aside: Aside
    /// 방에서 펴 둔 갈래. 다른 데로 가면 다시 대화다.
    var roomPart = RoomPart.talk
    /// 왼쪽 목록을 펴 두었나.
    private(set) var isListOn: Bool
    /// 좁은 창에서 살펴보기 대신 목록을 펴 두었나.
    private(set) var isListFirst = false
    /// 대화에 집중: 목록과 살펴보기를 모두 접어 둔다.
    private(set) var isQuiet = false
    /// 창의 너비. 무엇을 나란히 놓을지 정한다.
    var width: CGFloat = 1240 { didSet { if width >= Fit.narrow, isListFirst { isListFirst = false } } }
    var height: CGFloat = 800
    /// 스레드 하나만 보는 창.
    let isSolo: Bool

    private var past: [Scene] = []
    private var ahead: [Scene] = []
    /// 메뉴마다 보던 자리.
    @ObservationIgnored private var left: [Menu: Scene] = [:]
    /// 마지막으로 보던 스레드나 방.
    @ObservationIgnored private var desk: Place?
    @ObservationIgnored private let kept: UserDefaults?

    /// `kept` 를 주면 탭과 보던 자리가 다음에 켤 때도 남는다. `place` 가 있으면 그 화면부터 연다.
    init(_ place: Place? = nil, kept: UserDefaults? = nil) {
        let old = kept.flatMap(Kept.init)
        self.kept = kept
        isSolo = false
        tabs = Tabs(old?.tabs ?? [])
        aside = Aside(isOn: old?.isAsideOn ?? true)
        isListOn = old?.isListOn ?? true
        scene = old?.scene ?? Scene(menu: .home, main: .home)
        desk = old?.desk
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

    var canGoBack: Bool { over != nil || !past.isEmpty }
    var canGoAhead: Bool { !ahead.isEmpty }
    var thread: Int? { scene.main?.thread }
    var room: String? { if case .room(let name, _) = scene.main { name } else { nil } }
    /// 스레드나 방을 보고 있나. 그럴 때만 탭과 살펴보기가 있다.
    var isAtDesk: Bool { scene.main?.isDesk == true }

    // MARK: 가기

    /// 어디서 부르든 여기로 온다. 결과와 파일처럼 곁에 두고 볼 것은 살펴보기 칸에, 나머지는 하던 일 자리에 연다.
    func go(_ place: Place) {
        switch place {
        case .room(let name, let part?):
            if let new = Over(part, of: name) {
                over = new
            } else {
                // 방은 하나다. 어느 갈래를 보는지는 따로 쥔다
                go(.room(name))
                roomPart = RoomPart(part)
            }
        case .receipt(let id, let room): over = .receipt(id, in: room)
        case .wide(let target): over = .wide(target)
        case .look(let target): over = .look(target)
        case .edit(let path, let root): over = .edit(path, in: root, isInside: over == .aside)
        case .search: over = .find
        case .settings, .trash, .archive, .pair, .help: over = .settings(place)
        case _ where place.isBeside:
            over = nil
            aside.open(place, thread, isDeeper: false)
            unfoldAside()
        default:
            over = nil
            if let menu = Menu(listing: place) { list(place, menu) } else { open(place) }
        }
    }

    /// 목록에서 고른 것. 만든 것은 곁에 둘 것이라도 하던 일 자리에 연다.
    func goFromList(_ place: Place) {
        if place.isBeside, !scene.menu.keepsDesk { show(Scene(menu: scene.menu, list: scene.list, main: place)) } else { go(place) }
    }

    /// 살펴보기 안에서 더 들어간다.
    func goFromAside(_ place: Place, _ plop: Plop) {
        if place.isBeside { aside.open(place, subject(plop), isDeeper: true) } else { go(place) }
    }

    /// 살펴보던 것에 대한 말을 지금 보이는 쓰는 칸에 적는다. 하던 일과 다른 데서 난 것이면 그 스레드로 간다.
    func jot(_ words: String, about thread: Int?, _ plop: Plop) {
        over = nil
        let owner = plop.threads.bench.value?.first { $0.id == thread }
        if let room, owner == nil || owner?.project == room { return plop.pens[.room(room)].put(words) }
        guard let thread = thread ?? self.thread else { return }
        if self.thread != thread { go(.thread(thread)) }
        plop.pens[.thread(thread)].put(words)
    }

    /// 다른 메뉴로 가면 보던 자리로. 접어 둔 목록은 편다. 작업실에서 또 누르면 그 프로젝트의 방으로(room).
    func pick(_ menu: Menu, room: String? = nil) {
        over = nil
        if menu == scene.menu, menu == .bench, let room {
            open(.room(room))
        } else if menu.keepsDesk {
            show(Scene(menu: menu, list: menu.first, main: isAtDesk ? scene.main : desk))
        } else {
            show(menu == scene.menu ? Scene(menu: menu, list: menu.first, main: menu == .home ? .home : scene.main) : left[menu] ?? menu.scene)
        }
        if menu != .home { unfoldList() }
    }

    func back() {
        if over != nil { over = nil } else if let last = past.popLast() { ahead.append(scene); land(last) }
    }
    func forward() { if let next = ahead.popLast() { past.append(scene); land(next) } }

    /// 돌아갈 데를 남기지 않고 하던 일만 채운다. 메뉴를 열었을 때 무엇을 먼저 보일지 자료를 보고 정한 것이다.
    func fill(_ place: Place) {
        land(Scene(menu: scene.menu, list: scene.list, main: place))
        unfoldAside(isAsked: false)
    }

    private func list(_ place: Place, _ menu: Menu) {
        // 메모와 자동화의 목록은 갈래마다 갈라지지 않고 하나다
        if [.home, .memos, .auto].contains(menu) || place == menu.first { return pick(menu) }
        show(Scene(menu: menu, list: place, main: menu == scene.menu ? scene.main : left[menu]?.main))
        unfoldList()
    }

    private func open(_ place: Place) {
        var new = Scene(menu: Menu(opening: place) ?? scene.menu, main: place)
        // 내 차례와 기록에서 연 스레드는 그 목록 곁에 둔다
        if place.isDesk, scene.menu.keepsDesk { new.menu = scene.menu }
        new.list = new.menu == scene.menu ? scene.list : new.menu.first
        show(new)
    }

    /// 그 프로젝트의 새 스레드를 적는 창. 고른 프로젝트가 없으면 프로젝트부터 만든다.
    func start(in project: String?) { over = project.map { .scope($0, isNew: true) } ?? .project }

    /// 모든 스레드를 한 목록으로. 나무는 곁에 그대로 있다.
    func openAll() {
        over = nil
        show(Scene(menu: .bench, list: .bench, main: .bench))
    }

    /// plop 과 나눈 대화를 하던 일 자리에. 기록의 목록은 곁에 그대로 있다.
    func openTalk() {
        over = nil
        show(Scene(menu: .record, list: .record, main: .record))
    }

    /// 만든 것을 모두 그림으로. 목록은 곁에 그대로 있다.
    func openWall() {
        over = nil
        show(Scene(menu: .made, list: scene.menu == .made ? scene.list : .made, main: .made))
    }

    private func show(_ new: Scene) {
        guard new != scene else { return }
        // 새 스레드 화면은 스레드가 되고 나면 돌아갈 데가 아니다. 아직 아무것도 펴지 않은 자리도 그렇다
        if case .newThread = scene.main, new.main?.thread != nil {} else if scene.main != nil { past.append(scene) }
        if past.count > 50 { past.removeFirst() }
        ahead = []
        land(new)
    }

    private func land(_ new: Scene) {
        if new.main != scene.main {
            aside.clear()
            roomPart = .talk
        }
        left[scene.menu] = scene
        scene = new
        if let main = new.main, main.isDesk { desk = main }
        if let id = new.main?.thread { tabs.open(id) }
        keep()
    }

    // MARK: 탭

    /// 보던 탭을 닫으면 그 프로젝트의 방(room)으로 간다.
    func close(tab id: Int, room: String?) {
        let next = tabs.close(id)
        if thread == id { land(Scene(menu: scene.menu, list: scene.list, main: room.map { .room($0) } ?? next.map { .thread($0) })) }
        keep()
    }

    /// 여럿을 닫는다. 보고 있던 것까지 닫히면 남긴 탭을 보인다.
    func close(_ ids: [Int], keeping id: Int) {
        tabs.close(ids)
        if let thread, !tabs.all.contains(where: { $0.id == thread }) { go(.thread(id)) }
        keep()
    }

    /// 보고 있던 스레드가 지워졌다. 그 프로젝트의 방(room)을, 프로젝트가 없으면 옆의 탭을 보인다.
    func skip(to room: String?, among rows: [Int]) {
        let ids = tabs.all.map(\.id)
        let at = thread.flatMap(ids.firstIndex) ?? 0
        let next = ids.indices.sorted { abs($0 - at) < abs($1 - at) }.map { ids[$0] }.first { rows.contains($0) }
        desk = nil
        land(Scene(menu: scene.menu, list: scene.list, main: room.map { .room($0) } ?? next.map { .thread($0) }))
    }

    func reopen() { if let id = tabs.reopen() { go(.thread(id)) } }

    // MARK: 칸

    /// 목록을 접고 편다. 좁은 창에서는 목록과 살펴보기 가운데 하나만 편다.
    func flipList() {
        let isOn = Fit(self).hasList
        isQuiet = false
        if width < Fit.narrow {
            if isOn, !isListFirst { isListOn = false }
            isListFirst = !isOn
            if !isOn { isListOn = true }
        } else {
            isListOn = !isOn
        }
        keep()
    }

    func flipAside() {
        let isOn = Fit(self).hasSide
        if isOn { aside.fold() } else { unfoldAside() }
        keep()
    }

    /// 그 메뉴의 목록에서 갈라진 목록을 떠난다.
    func leaveList() { show(Scene(menu: scene.menu, list: scene.menu.first, main: scene.main)) }

    func flipQuiet() { isQuiet.toggle() }

    private func unfoldList() {
        guard scene.list != nil, !Fit(self).hasList else { return }
        isQuiet = false
        isListOn = true
        if width < Fit.narrow, isAtDesk { isListFirst = true }
    }

    /// 좁은 창에서는 살펴보기가 하던 일을 덮으므로, 부른 것(isAsked)이 아니면 열지 않는다.
    func unfoldAside(isAsked: Bool = true) {
        guard isAsked else { return }
        (isQuiet, isListFirst) = (false, false)
        if width < Fit.tight { over = .aside } else { aside.unfold() }
    }

    func keep() {
        guard let kept else { return }
        Kept(tabs: tabs.all, scene: scene, desk: desk, isListOn: isListOn, isAsideOn: aside.isOn).write(to: kept)
    }
}

extension Studio.Over {
    /// 방의 갈래 가운데 창으로 뜨는 것.
    init?(_ part: Place.Part, of room: String) {
        switch part {
        case .hand: self = .scope(room, isNew: false)
        case .fresh: self = .scope(room, isNew: true)
        case .note: self = .note(room)
        case .threads, .files, .know, .setup: return nil
        }
    }

    /// 이 창이 떠 있을 프로젝트.
    var room: String? {
        switch self {
        case .scope(let name, _), .receipt(_, let name), .note(let name): name
        default: nil
        }
    }
}

extension Studio.Menu {
    /// 그 메뉴를 처음 열었을 때의 목록.
    var first: Place? {
        switch self {
        case .home: nil
        case .bench: .bench
        case .turns: .turns
        case .memos: .memos
        case .made: .made
        case .auto: .auto(.bookings)
        case .record: .record
        }
    }

    var scene: Studio.Scene { Studio.Scene(menu: self, list: first, main: self == .home ? .home : nil) }

    /// 그 메뉴의 목록 칸에 놓이는 화면.
    init?(listing place: Place) {
        switch place {
        case .home: self = .home
        case .bench: self = .bench
        case .turns: self = .turns
        case .memos, .tips: self = .memos
        case .made: self = .made
        case .auto: self = .auto
        case .record: self = .record
        default: return nil
        }
    }

    /// 하던 일 자리에 열릴 때 곁에 둘 메뉴. nil 이면 지금 메뉴 그대로.
    init?(opening place: Place) {
        switch place {
        case .thread, .newThread, .room, .projects, .archive: self = .bench
        case .memo, .tip: self = .memos
        case .booking, .plan, .addon, .watch, .memory, .calendar, .brains: self = .auto
        default: return nil
        }
    }
}

extension Place {
    /// 하던 일을 덮지 않고 곁에 두고 볼 것.
    var isBeside: Bool {
        switch self {
        case .result, .changes, .clash, .pull, .branch, .show, .folder, .page, .terminal, .job, .seat: true
        default: false
        }
    }

    /// 쓰던 말이나 파일을 그 창에서 펴는 것.
    var isPen: Bool {
        switch self {
        case .wide, .look, .edit: true
        default: false
        }
    }

    /// 스레드와 방. 위에 탭이 놓이고 오른쪽에 살펴보기가 있다.
    var isDesk: Bool {
        switch self {
        case .thread, .room, .newThread: true
        default: false
        }
    }
}
