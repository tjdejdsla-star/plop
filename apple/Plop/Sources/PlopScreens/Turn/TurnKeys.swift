import SwiftUI

/// 글쇠로 답하기. 1·2·3 과 Enter 는 지금 카드에, 위아래 화살표는 카드를 옮긴다.
enum TurnKey: Equatable {
    case number(Int), enter, up, down
}

extension View {
    /// Mac 에서만. 글 쓰는 칸에 커서가 있으면 받지 않는다. 받았으면 참을 돌려준다.
    func turnKeys(_ press: @escaping (TurnKey) -> Bool) -> some View {
        #if os(macOS)
        background { KeyEar(press: press).accessibilityHidden(true) }
        #else
        self
        #endif
    }
}

#if os(macOS)
import AppKit

/// SwiftUI 의 글쇠는 초점이 있는 화면에만 온다. 카드에는 초점이 없어서 창으로 오는 글쇠를 곁에서 듣는다.
private struct KeyEar: NSViewRepresentable {
    let press: (TurnKey) -> Bool

    func makeNSView(context: Context) -> Ear { Ear() }
    func updateNSView(_ ear: Ear, context: Context) { ear.press = press }
    static func dismantleNSView(_ ear: Ear, coordinator: ()) { ear.stop() }

    final class Ear: NSView {
        var press: (TurnKey) -> Bool = { _ in false }
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                let heard = MainActor.assumeIsolated { self?.hears(event) ?? false }
                return heard ? nil : event
            }
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }

        private func hears(_ event: NSEvent) -> Bool {
            guard event.window === window, window?.isKeyWindow == true, !isHiddenOrHasHiddenAncestor, !event.isARepeat,
                event.modifierFlags.isDisjoint(with: [.command, .option, .control, .shift]), !(window?.firstResponder is NSText),
                let key = Self.key(event)
            else { return false }
            return press(key)
        }

        private static func key(_ event: NSEvent) -> TurnKey? {
            switch event.keyCode {
            case 36, 76: return .enter
            case 125: return .down
            case 126: return .up
            default:
                guard let number = event.charactersIgnoringModifiers.flatMap(Int.init), (1...3).contains(number) else { return nil }
                return .number(number)
            }
        }
    }
}
#endif
