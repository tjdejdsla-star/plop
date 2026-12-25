import AppKit
import PlopScreens
import SwiftUI

/// 닫기·최소화·확대 단추의 자리. 보통 창에서는 시스템이 놓은 것을 옮기지 않고 비워만 둔다.
/// 전체 화면에서는 시스템이 단추를 감추므로 같은 자리에 같은 단추를 놓는다. 로고는 언제나 이 오른쪽에서 시작한다.
struct WindowButtons: NSViewRepresentable {
    static let size = CGSize(width: 68, height: 28)

    func makeNSView(context: Context) -> Strip { Strip(frame: CGRect(origin: .zero, size: Self.size)) }
    func updateNSView(_ view: Strip, context: Context) {}

    final class Strip: NSView {
        private static let kinds: [(NSWindow.ButtonType, Selector, String)] = [
            (.closeButton, #selector(shut), say("닫기")), (.miniaturizeButton, #selector(tuck), say("최소화")),
            (.zoomButton, #selector(leave), say("전체 화면 종료")),
        ]
        private var ears: [any NSObjectProtocol] = []
        /// 전체 화면인 창은 바로 내려가지 않는다. 먼저 빠져나온 다음에 내린다.
        private var isTucking = false

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            ears.forEach(NotificationCenter.default.removeObserver)
            ears = []
            guard let window else { return }
            if subviews.isEmpty { place() }
            isHidden = !window.styleMask.contains(.fullScreen)
            hear(NSWindow.didEnterFullScreenNotification, window) { $0.isHidden = false }
            hear(NSWindow.didExitFullScreenNotification, window) { strip in
                strip.isHidden = true
                guard strip.isTucking else { return }
                strip.isTucking = false
                strip.window?.miniaturize(nil)
            }
        }

        private func place() {
            for (i, (kind, act, words)) in Self.kinds.enumerated() {
                guard let button = NSWindow.standardWindowButton(kind, for: [.titled, .closable, .miniaturizable, .resizable]) else { continue }
                (button.target, button.action, button.toolTip) = (self, act, words)
                button.setAccessibilityLabel(words)
                button.setFrameOrigin(NSPoint(x: 14 + CGFloat(i) * 20 - button.frame.width / 2, y: (WindowButtons.size.height - button.frame.height) / 2))
                addSubview(button)
            }
        }

        private func hear(_ name: Notification.Name, _ window: NSWindow, _ act: @escaping @MainActor (Strip) -> Void) {
            ears.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { if let self { act(self) } }
            })
        }

        @objc private func shut() { window?.performClose(nil) }

        @objc private func tuck() {
            isTucking = true
            window?.toggleFullScreen(nil)
        }

        @objc private func leave() { window?.toggleFullScreen(nil) }
    }
}
