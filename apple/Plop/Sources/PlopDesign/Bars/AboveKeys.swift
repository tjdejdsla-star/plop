import SwiftUI

extension View {
    /// 글자판에 깔리면 깔린 만큼 올라온다. 어떤 아이폰은 사진을 붙이고 쓸 때 안전 영역이 글자판보다 작게 와서 단추 줄이 그 뒤로 들어간다.
    @ViewBuilder func clearsKeys() -> some View {
        #if os(iOS)
        modifier(AboveKeys())
        #else
        self
        #endif
    }
}

#if os(iOS)
import UIKit

private struct AboveKeys: ViewModifier {
    @State private var lift: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        content
            .background {
                Sounding(lift: lift) { new in withAnimation(calm ? nil : .easeOut(duration: 0.18)) { lift = new } }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
            .padding(.bottom, lift)
    }
}

/// 막대의 아래 끝과 글자판의 위 끝을 잰다. 제자리면 아무것도 하지 않는다.
private struct Sounding: UIViewRepresentable {
    let lift: CGFloat
    let raise: (CGFloat) -> Void

    func makeUIView(context: Context) -> Probe { Probe() }

    func updateUIView(_ view: Probe, context: Context) {
        view.lift = lift
        view.raise = raise
    }

    static func dismantleUIView(_ view: Probe, coordinator: ()) { view.rest() }

    final class Probe: UIView {
        var lift: CGFloat = 0
        var raise: (CGFloat) -> Void = { _ in }
        /// 글자판이 다 올라왔을 때의 자리(화면에서). 내려가 있으면 nil.
        private static var keys: CGRect?
        private var look: Task<Void, Never>?

        init() {
            super.init(frame: .zero)
            isUserInteractionEnabled = false
            for name in [UIResponder.keyboardWillChangeFrameNotification, UIResponder.keyboardDidChangeFrameNotification] {
                NotificationCenter.default.addObserver(self, selector: #selector(moved), name: name, object: nil)
            }
            NotificationCenter.default.addObserver(self, selector: #selector(hid), name: UIResponder.keyboardWillHideNotification, object: nil)
        }

        required init?(coder: NSCoder) { nil }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            if window == nil { rest() } else { measure() }
        }

        override func safeAreaInsetsDidChange() {
            super.safeAreaInsetsDidChange()
            if look == nil { measure() }
        }

        @objc private func moved(_ note: Notification) {
            Self.keys = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect
            measure()
        }

        @objc private func hid() {
            Self.keys = nil
            rest()
            if lift != 0 { raise(0) }
        }

        func rest() {
            look?.cancel()
            look = nil
        }

        /// 움직임이 멎기를 기다려 견준다. 올리면 자리가 바뀌므로 다시 멎은 뒤 한 번 더 본다.
        private func measure() {
            rest()
            guard window != nil, Self.keys != nil else { return }
            look = Task { [weak self] in
                var (last, still, fixes): (CGFloat, Int, Int) = (-1, 0, 0)
                for _ in 0..<24 {
                    try? await Task.sleep(for: .milliseconds(60))
                    guard !Task.isCancelled, let self, let window else { return }
                    // 목록을 쓸어 글자판을 손으로 내리는 동안에는 재지 않는다
                    if RunLoop.main.currentMode == .tracking { continue }
                    guard let top = Self.top(in: window) else { break }
                    let bottom = convert(bounds, to: window).maxY
                    if abs(bottom - last) > 0.5 { (last, still) = (bottom, 0); continue }
                    still += 1
                    guard still >= 2 else { continue }
                    let want = min(240, max(0, lift + bottom - top))
                    guard abs(want - lift) > 1, fixes < 4 else { break }
                    (fixes, still) = (fixes + 1, 0)
                    raise(want)
                }
                self?.look = nil
            }
        }

        /// 창에서 글자판의 위 끝. 떠 있는 작은 글자판이나 다른 창의 것이면 nil.
        private static func top(in window: UIWindow) -> CGFloat? {
            guard let keys else { return nil }
            let place = window.convert(keys, from: window.screen.coordinateSpace)
            let cover = place.intersection(window.bounds)
            guard !cover.isNull, cover.height > 1, cover.width >= window.bounds.width * 0.75, place.maxY >= window.bounds.maxY - 1 else { return nil }
            // 알림이 실제보다 작게 올 때가 있다. 안내선이 뚜렷이 위에 있으면 그쪽을 따른다
            let guide = window.keyboardLayoutGuide.layoutFrame
            let isSane = guide.height > 120 && guide.minY > window.bounds.height * 0.3
            return isSane && cover.minY - guide.minY > 30 ? guide.minY : cover.minY
        }
    }
}
#endif
