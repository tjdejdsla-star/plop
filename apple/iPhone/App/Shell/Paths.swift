import PlopScreens
import SwiftUI

/// 아래 탭과, 탭마다 밀어 넣은 화면들.
@Observable final class Paths {
    enum Tab: String, CaseIterable, Identifiable {
        case home, memos, bench, projects
        var id: Self { self }
    }

    var tab = Tab.home
    private var stacks: [Tab: [Place]] = [:]

    init(_ place: Place?) { if let place { go(place) } }

    subscript(tab: Tab) -> [Place] {
        get { stacks[tab] ?? [] }
        set { stacks[tab] = newValue }
    }

    func go(_ place: Place) {
        if let root = Self.root(place) {
            tab = root
            stacks[root] = []
        } else if stacks[tab]?.last != place {
            stacks[tab, default: []].append(place)
        }
    }

    func back() { _ = stacks[tab]?.popLast() }

    private static func root(_ place: Place) -> Tab? {
        switch place {
        case .home: .home
        case .memos: .memos
        case .bench: .bench
        case .projects: .projects
        default: nil
        }
    }
}
