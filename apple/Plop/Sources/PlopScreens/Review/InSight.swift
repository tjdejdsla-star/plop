import SwiftUI

extension View {
    /// 글자판이 올라와도 쓰는 칸과 그 아래 단추가 가리지 않게 굴려 준다. 아이폰만 그렇다.
    func inSight(_ isOn: Bool = true) -> some View {
        #if os(iOS)
        background { if isOn { Probe().allowsHitTesting(false).accessibilityHidden(true) } }
        #else
        self
        #endif
    }
}

#if os(iOS)
private struct Probe: UIViewRepresentable {
    func makeUIView(context: Context) -> ProbeView { ProbeView() }
    func updateUIView(_ view: ProbeView, context: Context) {}
}

private final class ProbeView: UIView {
    override func didMoveToWindow() {
        super.didMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        guard window != nil else { return }
        NotificationCenter.default.addObserver(self, selector: #selector(surface), name: UIResponder.keyboardDidShowNotification, object: nil)
        // 다른 줄로 옮겨 앉을 때는 글자판이 이미 올라와 있어 알림이 오지 않는다
        Task {
            try? await Task.sleep(for: .milliseconds(250))
            surface()
        }
    }

    @objc private func surface() {
        guard window != nil, let scroll = sequence(first: self as UIView, next: \.superview).first(where: { $0 is UIScrollView }) as? UIScrollView else { return }
        scroll.scrollRectToVisible(convert(bounds.insetBy(dx: 0, dy: -12), to: scroll), animated: !UIAccessibility.isReduceMotionEnabled)
    }
}
#endif
