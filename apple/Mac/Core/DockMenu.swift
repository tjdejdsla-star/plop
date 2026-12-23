import AppKit
import PlopScreens
import PlopStore

/// Dock 의 물방울과 메뉴 막대의 물방울을 오른쪽으로 눌렀을 때의 메뉴.
enum DockMenu {
    static func make(_ plop: Plop?, doors: Doors, quick: (() -> Void)?) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        if let plop, plop.work.count > 0 {
            menu.addItem(line(say("내 차례 \(plop.work.count)개")) { doors.go(.turns) })
            menu.addItem(.separator())
        }
        menu.addItem(line(say("새 스레드")) { doors.go(.newThread()) })
        if let quick { menu.addItem(line(say("한 줄 쓰기"), quick)) }
        if let plop {
            let isPaused = plop.work.isPaused
            menu.addItem(.separator())
            menu.addItem(line(isPaused ? say("다시 시작") : say("잠시 멈추기")) { plop.hold(!isPaused) })
        }
        return menu
    }

    private static func line(_ title: String, _ act: @escaping () -> Void) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: #selector(Act.run), keyEquivalent: ""), act = Act(act)
        item.target = act
        // target 은 붙들지 않는다. 메뉴가 살아 있는 동안 함께 있게 줄에 매어 둔다
        item.representedObject = act
        return item
    }

    private final class Act: NSObject {
        private let act: () -> Void
        init(_ act: @escaping () -> Void) { self.act = act }
        @objc func run() { act() }
    }
}
