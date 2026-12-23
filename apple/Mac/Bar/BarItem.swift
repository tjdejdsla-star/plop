import AppKit
import PlopStore
import SwiftUI

/// 메뉴 막대의 물방울과, 누르면 그 아래에 펼쳐지는 판. 오른쪽을 누르면 작은 메뉴.
final class BarItem: NSObject {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    private let panel: SlipPanel
    private let menu: () -> NSMenu
    private var closed = ContinuousClock.now - .seconds(9)

    init<Face: View>(menu: @escaping () -> NSMenu, @ViewBuilder _ face: () -> Face) {
        self.menu = menu
        panel = SlipPanel(BarView.room, level: .popUpMenu, face)
        super.init()
        panel.left = { [weak self] in self?.close() }
        guard let button = item.button else { return }
        button.image = BarSign.drop()
        button.imagePosition = .imageLeading
        button.target = self
        button.action = #selector(press)
        button.sendAction(on: [.leftMouseDown, .rightMouseDown])
    }

    func show(_ glance: Glance, isUp: Bool) {
        guard let button = item.button else { return }
        button.attributedTitle = BarSign.words(glance)
        // 쉬게 해 두었거나 본체가 꺼져 있으면 흐리게
        button.appearsDisabled = !isUp || glance.isPaused
        button.setAccessibilityLabel(BarSign.spoken(glance))
    }

    func close() {
        guard panel.isVisible else { return }
        closed = .now
        panel.orderOut(nil)
        item.button?.highlight(false)
    }

    @objc private func press() {
        if NSApp.currentEvent?.type == .rightMouseDown { return pop() }
        // 펼친 채로 물방울을 누르면 판이 먼저 닫히고 나서 여기로 온다. 닫으려고 누른 것이다
        guard !panel.isVisible, ContinuousClock.now - closed > .milliseconds(250) else { return close() }
        open()
    }

    private func pop() {
        close()
        item.menu = menu()
        item.button?.performClick(nil)
        item.menu = nil
    }

    private func open() {
        guard let button = item.button, let bar = button.window, let screen = bar.screen ?? .main else { return }
        let spot = bar.convertToScreen(button.convert(button.bounds, to: nil)), size = panel.frame.size, edge = screen.visibleFrame
        let x = min(max(spot.midX - size.width / 2, edge.minX), edge.maxX - size.width)
        panel.setFrameOrigin(CGPoint(x: x, y: spot.minY - size.height - 4))
        panel.makeKeyAndOrderFront(nil)
        DispatchQueue.main.async { button.highlight(true) }
    }
}
