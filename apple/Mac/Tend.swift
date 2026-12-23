import AppKit

/// 앱 전체를 돌본다. 창을 모두 닫아도 plop 은 메뉴 막대에 남아 일한다.
final class Tend: NSObject, NSApplicationDelegate {
    private var ear: Any?

    func applicationDidFinishLaunching(_ note: Notification) {
        // SwiftUI 는 메뉴를 열어 볼 때만 줄의 흐림을 고친다. 그 사이에 할 수 있게 된 일도 글쇠가 먹도록, 글쇠가 오면 먼저 고친다
        ear = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            if !event.modifierFlags.isDisjoint(with: [.command, .control, .option]) { NSApp.mainMenu?.freshen() }
            return event
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}

private extension NSMenu {
    func freshen() {
        for menu in items.compactMap(\.submenu) { menu.delegate?.menuNeedsUpdate?(menu) }
    }
}
