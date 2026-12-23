import AppKit

/// 앱 전체를 돌본다. 창을 모두 닫아도 plop 은 메뉴 막대에 남아 일한다.
final class Tend: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}
