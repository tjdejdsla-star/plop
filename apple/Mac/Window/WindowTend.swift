import AppKit
import SwiftUI

/// 창의 신호등 단추를 돌본다: 제목 막대의 가운데에 맞추고, 전체 화면이면 그 자리를 비우지 않게 알린다.
/// 도구 막대를 두면 저절로 가운데로 오지만, 시스템이 구르는 화면 위를 덮어 제목 막대의 단추까지 지운다.
struct WindowTend: NSViewRepresentable {
    @Binding var hasLights: Bool

    func makeNSView(context: Context) -> Tender { Tender { hasLights = $0 } }
    func updateNSView(_ view: Tender, context: Context) {}

    final class Tender: NSView {
        private let tell: (Bool) -> Void
        private var ears: [any NSObjectProtocol] = []
        private static let lights: [NSWindow.ButtonType] = [.closeButton, .miniaturizeButton, .zoomButton]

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
            guard let window else { return }
            guard let bar = window.standardWindowButton(.closeButton)?.superview?.superview else {
                Task { tell(false) }
                return
            }
            hear(NSWindow.willEnterFullScreenNotification, window) { [weak self] in self?.tell(false) }
            hear(NSWindow.didExitFullScreenNotification, window) { [weak self] in
                self?.tell(true)
                self?.center(bar, in: window)
            }
            // 창의 크기가 바뀌면 시스템이 막대와 단추를 차례로 제자리에 돌려놓는다. 그때마다 다시 맞춘다
            for view in [bar] + Self.lights.compactMap(window.standardWindowButton) {
                view.postsFrameChangedNotifications = true
                hear(NSView.frameDidChangeNotification, view) { [weak self] in self?.settle(bar, in: window) }
            }
            let hasLights = !window.styleMask.contains(.fullScreen)
            // 지금은 화면을 그리는 중이라 상태를 바꿀 수 없다
            Task {
                center(bar, in: window)
                tell(hasLights)
            }
        }

        /// 시스템이 자리를 잡는 도중이면 우리가 옮긴 다음에 또 옮긴다. 옮긴 것이 있으면 다 잡힌 뒤에 한 번 더 본다.
        private func settle(_ bar: NSView, in window: NSWindow) {
            guard center(bar, in: window) else { return }
            Task { center(bar, in: window) }
        }

        /// 옮긴 것이 있으면 참.
        @discardableResult private func center(_ bar: NSView, in window: NSWindow) -> Bool {
            guard !window.styleMask.contains(.fullScreen), let frame = bar.superview?.bounds else { return false }
            let wanted = NSRect(x: 0, y: frame.height - TitleBar.height, width: frame.width, height: TitleBar.height)
            var isMoved = bar.frame != wanted
            if isMoved { bar.frame = wanted }
            for (i, button) in Self.lights.compactMap(window.standardWindowButton).enumerated() {
                let spot = NSPoint(x: 19 + CGFloat(i) * 23, y: (TitleBar.height - button.frame.height) / 2)
                guard button.frame.origin != spot else { continue }
                button.setFrameOrigin(spot)
                isMoved = true
            }
            return isMoved
        }

        private func hear(_ name: Notification.Name, _ from: AnyObject, _ act: @escaping @MainActor () -> Void) {
            ears.append(NotificationCenter.default.addObserver(forName: name, object: from, queue: .main) { _ in MainActor.assumeIsolated(act) })
        }
    }
}
