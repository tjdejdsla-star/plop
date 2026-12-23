import PlopScreens
import SwiftUI

/// 창이 지금 보여 주는 것. 눌러 온 길을 기억해 앞뒤로 오간다.
@Observable final class Studio {
    enum Menu: String, CaseIterable, Identifiable {
        case home, bench, turns, memos, made, auto, record, settings
        var id: Self { self }
    }

    /// 한 장면: 왼쪽 메뉴, 가운데, 오른쪽 옆 칸.
    struct Scene: Equatable {
        var menu = Menu.home
        var main = Place.home
        var side: Place?
    }

    private(set) var scene = Scene()
    /// 작업실에 열어 둔 스레드들.
    private(set) var tabs: [Int] = []
    private var past: [Scene] = []
    private var ahead: [Scene] = []

    init(_ place: Place) { go(place) }

    var canGoBack: Bool { !past.isEmpty }
    var canGoAhead: Bool { !ahead.isEmpty }

    func go(_ place: Place) {
        var new = scene
        switch place {
        case .thread(let id, _):
            if !tabs.contains(id) { tabs.append(id) }
            new.menu = scene.menu == .turns ? .turns : .bench
            new.main = place
        case .result, .changes, .show, .folder, .page, .terminal, .job: new.side = place
        case .memo: new = Scene(menu: .memos, main: place)
        case .booking, .plan: new = Scene(menu: .auto, main: place)
        case .room, .newThread: new = Scene(menu: .bench, main: place)
        default: new = Scene(menu: Self.menu(of: place) ?? scene.menu, main: place)
        }
        show(new)
    }

    func pick(_ menu: Menu) { show(Scene(menu: menu, main: Self.first(of: menu))) }
    func closeSide() { scene.side = nil }

    func close(tab id: Int) {
        guard let i = tabs.firstIndex(of: id) else { return }
        tabs.remove(at: i)
        guard case .thread(id, _) = scene.main else { return }
        let next = tabs.indices.contains(i) ? tabs[i] : tabs.last
        show(Scene(menu: scene.menu, main: next.map { .thread($0) } ?? Self.first(of: scene.menu)))
    }

    func back() { if let last = past.popLast() { ahead.append(scene); scene = last } }
    func forward() { if let next = ahead.popLast() { past.append(scene); scene = next } }

    private func show(_ new: Scene) {
        guard new != scene else { return }
        past.append(scene)
        if past.count > 50 { past.removeFirst() }
        ahead = []
        scene = new
    }

    private static func first(of menu: Menu) -> Place {
        switch menu {
        case .home: .home
        case .bench: .bench
        case .turns: .turns
        case .memos: .memos
        case .made: .made
        case .auto: .auto(.bookings)
        case .record: .record
        case .settings: .settings(nil)
        }
    }

    private static func menu(of place: Place) -> Menu? {
        switch place {
        case .home: .home
        case .bench, .projects, .archive: .bench
        case .turns: .turns
        case .memos, .tips: .memos
        case .made: .made
        case .auto: .auto
        case .record: .record
        case .settings, .trash, .help: .settings
        default: nil
        }
    }
}
