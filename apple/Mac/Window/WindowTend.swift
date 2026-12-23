import AppKit
import SwiftUI

/// 창 자체를 돌본다: 신호등 단추를 제목 막대의 가운데에 맞추고, 전체 화면이면 그 자리를 비우지 않게 알린다.
struct WindowTend: NSViewRepresentable {
    @Binding var hasLights: Bool

    func makeNSView(context: Context) -> Tender { Tender { hasLights = $0 } }
    func updateNSView(_ view: Tender, context: Context) {}

    final class Tender: NSView {
        private let tell: (Bool) -> Void
        private var ears: [any NSObjectProtocol] = []

        init(tell: @escaping (Bool) -> Void) {
            self.tell = tell
            super.init(frame: .zero)
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            ears.forEach(NotificationCenter.default.removeObserver)
            ears = []
            guard let window, window.styleMask.contains(.titled) else { return }
            // 비어 있는 도구 막대를 두면 신호등이 제목 막대 높이의 가운데로 내려온다
            if window.toolbar == nil { window.toolbar = NSToolbar() }
            window.toolbarStyle = .unified
            window.titlebarSeparatorStyle = .none
            hear(NSWindow.willEnterFullScreenNotification, window) { [weak self] in
                window.toolbar?.isVisible = false
                self?.tell(false)
            }
            hear(NSWindow.willExitFullScreenNotification, window) { [weak self] in
                window.toolbar?.isVisible = true
                self?.tell(true)
            }
            let hasLights = !window.styleMask.contains(.fullScreen)
            // 지금은 화면을 그리는 중이라 상태를 바꿀 수 없다
            Task { tell(hasLights) }
        }

        private func hear(_ name: Notification.Name, _ window: NSWindow, _ act: @escaping @MainActor () -> Void) {
            ears.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { _ in MainActor.assumeIsolated(act) })
        }
    }
}
