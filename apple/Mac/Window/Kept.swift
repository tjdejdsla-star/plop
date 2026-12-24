import Foundation
import PlopScreens

/// 다음에 켤 때 그대로 돌아올 것.
struct Kept: Codable {
    let tabs: [Tabs.Tab]
    let isListOn: Bool
    let isAsideOn: Bool
    private let menu: String
    private let list: URL?
    private let main: URL?
    private let last: URL?

    private static let key = "studio"

    init(tabs: [Tabs.Tab], scene: Studio.Scene, desk: Place?, isListOn: Bool, isAsideOn: Bool) {
        self.tabs = tabs
        self.isListOn = isListOn
        self.isAsideOn = isAsideOn
        menu = scene.menu.rawValue
        list = scene.list?.url
        main = scene.main?.url
        last = desk?.url
    }

    init?(_ defaults: UserDefaults) {
        guard let data = defaults.data(forKey: Self.key), let old = try? JSONDecoder().decode(Kept.self, from: data) else { return nil }
        self = old
    }

    func write(to defaults: UserDefaults) {
        if let data = try? JSONEncoder().encode(self) { defaults.set(data, forKey: Self.key) }
    }

    /// 마지막으로 보던 스레드나 방.
    var desk: Place? { last.flatMap { Place($0) } }

    var scene: Studio.Scene? {
        guard let menu = Studio.Menu(rawValue: menu) else { return nil }
        let scene = Studio.Scene(menu: menu, list: list.flatMap { Place($0) }, main: main.flatMap { Place($0) })
        return scene.list == nil && scene.main == nil ? nil : scene
    }
}
