import AppKit
import PlopScreens
import PlopStore
import SwiftUI

/// 어느 앱에서나 부르는 한 줄 창. 쓰던 앱은 뒤로 물러나지 않는다.
final class Quick {
    @Observable final class State {
        fileprivate(set) var isShown = false
        /// 여기서 보낸 말들. 이 말의 답만 여기서 내쉰다.
        var asked: [String] = []
        init(isShown: Bool = false) { self.isShown = isShown }
    }

    private let state = State()
    private let computers: Computers
    private let panel: SlipPanel
    /// 열 때 붙어 있던 것의 수. 늘었으면 파일을 끌어다 놓은 것이다.
    private var files = 0

    init(computers: Computers, show: @escaping (Place?) -> Void) {
        self.computers = computers
        let state = state
        let (door, shut) = (Shut(), show)
        panel = SlipPanel(QuickView.room, level: .floating) {
            QuickView(state: state, computers: computers) { place in
                door.act()
                shut(place)
            }
        }
        door.act = { [weak self] in self?.close() }
        panel.left = { [weak self] in self?.close() }
        panel.stays = { [weak self] in self?.hasDropped() ?? false }
    }

    private final class Shut { var act: () -> Void = {} }

    func toggle() { if panel.isVisible { close() } else { open() } }

    /// 다른 앱에서 고른 글이 있으면 인용으로 놓는다.
    func open(citing words: String? = nil) {
        let mouse = NSEvent.mouseLocation
        if let screen = NSScreen.screens.first(where: { $0.frame.contains(mouse) }) ?? .main {
            let room = screen.visibleFrame, size = panel.frame.size
            panel.setFrameOrigin(CGPoint(x: room.midX - size.width / 2, y: room.maxY - room.height * 0.16 - size.height))
        }
        let pen = computers.plop?.pens[.home]
        files = pen?.files.count ?? 0
        panel.makeKeyAndOrderFront(nil)
        state.isShown = true
        if let words { pen?.cite(words) }
        pen?.isTyping = true
    }

    func close() {
        guard panel.isVisible else { return }
        state.isShown = false
        panel.orderOut(nil)
    }

    private func hasDropped() -> Bool {
        let now = computers.plop?.pens[.home].files.count ?? 0
        defer { files = now }
        return now > files
    }
}
