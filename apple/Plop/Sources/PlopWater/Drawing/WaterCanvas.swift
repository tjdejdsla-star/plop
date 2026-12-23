import SwiftUI

/// 물을 그리는 판을 화면에 얹는다. 창이 가려지거나 앱이 뒤로 가면 멈춘다.
#if os(macOS)
struct WaterCanvas: NSViewRepresentable {
    let water: WaterDirector, paper: Color?

    func makeNSView(context: Context) -> Sheet { Sheet(Painter(water)) }
    func updateNSView(_ sheet: Sheet, context: Context) { sheet.painter?.dress(context.environment, paper) }
    static func dismantleNSView(_ sheet: Sheet, coordinator: ()) { sheet.painter?.stop() }

    final class Sheet: NSView {
        let painter: Painter?
        private var watch: Task<Void, Never>?

        init(_ painter: Painter?) {
            self.painter = painter
            super.init(frame: .zero)
            layer = painter?.layer
            wantsLayer = true
            layerContentsRedrawPolicy = .never
        }
        required init?(coder: NSCoder) { nil }

        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func setFrameSize(_ size: NSSize) { super.setFrameSize(size); fit() }
        override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); fit() }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            watch?.cancel()
            fit()
            look()
            guard let window else { return }
            watch = Task { [weak self] in
                for await _ in NotificationCenter.default.notifications(named: NSWindow.didChangeOcclusionStateNotification, object: window).map({ _ in }) { self?.look() }
            }
        }
        private func fit() { painter?.resize(to: bounds.size, scale: window?.backingScaleFactor ?? 2) }
        private func look() { painter?.isVisible = window?.occlusionState.contains(.visible) ?? false }
    }
}
#else
struct WaterCanvas: UIViewRepresentable {
    let water: WaterDirector, paper: Color?

    func makeUIView(context: Context) -> Sheet { Sheet(Painter(water)) }
    func updateUIView(_ sheet: Sheet, context: Context) {
        sheet.painter?.dress(context.environment, paper)
        sheet.isInFront = context.environment.scenePhase == .active
    }
    static func dismantleUIView(_ sheet: Sheet, coordinator: ()) { sheet.painter?.stop() }

    final class Sheet: UIView {
        let painter: Painter?
        var isInFront = false { didSet { look() } }

        init(_ painter: Painter?) {
            self.painter = painter
            super.init(frame: .zero)
            isUserInteractionEnabled = false
            if let painter { layer.addSublayer(painter.layer) }
        }
        required init?(coder: NSCoder) { nil }

        override func layoutSubviews() {
            super.layoutSubviews()
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            painter?.layer.frame = bounds
            CATransaction.commit()
            painter?.resize(to: bounds.size, scale: traitCollection.displayScale)
        }
        override func didMoveToWindow() { super.didMoveToWindow(); look() }
        private func look() { painter?.isVisible = isInFront && window != nil }
    }
}
#endif

private extension Painter {
    /// 화면의 밝기와 바탕 색을 따른다.
    func dress(_ around: EnvironmentValues, _ color: Color?) {
        isDark = around.colorScheme == .dark
        paper = color.map { let c = $0.resolve(in: around); return SIMD3(c.red, c.green, c.blue) }
    }
}
