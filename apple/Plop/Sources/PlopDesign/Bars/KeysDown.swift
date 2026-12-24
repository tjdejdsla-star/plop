import SwiftUI

public extension View {
    /// 이 자리를 누를 때는 글자판을 내리지 않는다. 쓰는 칸과 그 단추, 위에 뜨는 고르기에 단다.
    @ViewBuilder func keepsKeys() -> some View {
        #if os(iOS)
        background { KeyMark().allowsHitTesting(false).accessibilityHidden(true) }
        #else
        self
        #endif
    }

    /// 앱의 맨 바깥에 한 번. 글자판이 올라와 있을 때 쓰는 칸 밖을 톡 치면 내려간다. 누른 단추는 그대로 눌린다.
    @ViewBuilder func dropsKeys() -> some View {
        #if os(iOS)
        background { KeyProbe().allowsHitTesting(false).accessibilityHidden(true) }
        #else
        self
        #endif
    }
}

#if os(iOS)
/// 글자판을 내리지 않을 자리. 누른 순간에 창의 자리로 바꿔 보므로 밀려 있는 화면에서도 맞는다.
private struct KeyMark: UIViewRepresentable {
    final class Mark: UIView {
        static let all = NSHashTable<Mark>.weakObjects()
    }

    func makeUIView(context: Context) -> UIView {
        let mark = Mark()
        mark.isUserInteractionEnabled = false
        Mark.all.add(mark)
        return mark
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

/// 창에 놓이면 그 창의 톡을 듣게 한다.
private struct KeyProbe: UIViewRepresentable {
    final class Probe: UIView {
        override func didMoveToWindow() {
            super.didMoveToWindow()
            if let window { KeyTap.shared.listen(to: window) }
        }
    }

    func makeUIView(context: Context) -> UIView {
        let probe = Probe()
        probe.isUserInteractionEnabled = false
        return probe
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

private final class KeyTap: NSObject, UIGestureRecognizerDelegate {
    static let shared = KeyTap()
    private var isUp = false

    override private init() {
        super.init()
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(rose), name: UIResponder.keyboardWillShowNotification, object: nil)
        center.addObserver(self, selector: #selector(fell), name: UIResponder.keyboardWillHideNotification, object: nil)
    }

    func listen(to window: UIWindow) {
        guard window.gestureRecognizers?.contains(where: { $0.delegate === self }) != true else { return }
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        tap.cancelsTouchesInView = false
        tap.delaysTouchesEnded = false
        tap.delegate = self
        window.addGestureRecognizer(tap)
    }

    @objc private func rose() { isUp = true }
    @objc private func fell() { isUp = false }

    @objc private func tapped(_ tap: UITapGestureRecognizer) {
        if isUp { tap.view?.endEditing(true) }
    }

    func gestureRecognizer(_ tap: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        guard isUp, let window = touch.window else { return false }
        if sequence(first: touch.view, next: { $0?.superview }).contains(where: { $0 is any UITextInput }) { return false }
        let point = touch.location(in: window)
        return !KeyMark.Mark.all.allObjects.contains { mark in
            mark.window === window && mark.convert(mark.bounds, to: window).insetBy(dx: -4, dy: -6).contains(point)
        }
    }

    func gestureRecognizer(_ tap: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }
}
#endif
