import SwiftUI

/// 되풀이하는 작은 움직임. 화면 서버가 돌려서 앱의 주 스레드는 쉰다.
enum Loop {
    /// 한 바퀴에 1초 도는 고리.
    case ring(side: CGFloat, width: CGFloat, color: PlatformColor)
    /// 차례로 떠오르는 점 셋.
    case dots(side: CGFloat, gap: CGFloat, color: PlatformColor)
    /// 천천히 옅어졌다 돌아오는 판.
    case breath(radius: CGFloat, color: PlatformColor)
}

/// 움직이는 층을 담는 자리. 크기는 바깥에서 frame 으로 준다.
struct LoopMark {
    let loop: Loop
    @Environment(\.resting) private var resting

    init(_ loop: Loop) { self.loop = loop }

    private func update(_ view: LoopView) {
        view.loop = loop
        view.resting = resting
    }
}

#if os(macOS)
extension LoopMark: NSViewRepresentable {
    func makeNSView(context: Context) -> LoopView { LoopView() }
    func updateNSView(_ view: LoopView, context: Context) { update(view) }
}
#else
extension LoopMark: UIViewRepresentable {
    func makeUIView(context: Context) -> LoopView { LoopView() }
    func updateUIView(_ view: LoopView, context: Context) { update(view) }
}
#endif

final class LoopView: PlatformView {
    var loop: Loop? { didSet { refresh() } }
    var resting = false { didSet { if resting != oldValue { refresh() } } }
    private var parts: [CALayer] = []

    #if os(macOS)
    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.isGeometryFlipped = true
    }

    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func layout() { super.layout(); refresh() }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); refresh() }
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); refresh() }
    private var base: CALayer? { layer }
    private var density: CGFloat { window?.backingScaleFactor ?? 2 }
    private func inLook(_ act: () -> Void) { effectiveAppearance.performAsCurrentDrawingAppearance(act) }
    #else
    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        registerForTraitChanges([UITraitUserInterfaceStyle.self, UITraitAccessibilityContrast.self]) {
            (view: LoopView, _) in view.refresh()
        }
    }

    override func layoutSubviews() { super.layoutSubviews(); refresh() }
    override func didMoveToWindow() { super.didMoveToWindow(); refresh() }
    private var base: CALayer? { layer }
    private var density: CGFloat { traitCollection.displayScale }
    private func inLook(_ act: () -> Void) { traitCollection.performAsCurrent(act) }
    #endif

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    private func refresh() {
        parts.forEach { $0.removeFromSuperlayer() }
        parts = []
        guard let loop, let base, window != nil, bounds.width > 0 else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        inLook { parts = layers(loop) }
        for part in parts {
            part.contentsScale = density
            base.addSublayer(part)
        }
        if !resting { start(loop) }
        CATransaction.commit()
    }

    private func layers(_ loop: Loop) -> [CALayer] {
        let middle = CGPoint(x: bounds.midX, y: bounds.midY)
        switch loop {
        case let .ring(side, width, color):
            let ring = CAShapeLayer()
            ring.bounds = CGRect(x: 0, y: 0, width: side + width, height: side + width)
            ring.position = middle
            ring.path = Path { path in
                path.addArc(
                    center: CGPoint(x: ring.bounds.midX, y: ring.bounds.midY), radius: side / 2,
                    startAngle: .degrees(-90), endAngle: .degrees(-90 + 360 * 0.726), clockwise: false
                )
            }.cgPath
            ring.fillColor = nil
            ring.strokeColor = color.cgColor
            ring.lineWidth = width
            ring.lineCap = .round
            return [ring]
        case let .dots(side, gap, color):
            return (0..<3).map { index in
                let dot = CALayer()
                dot.bounds = CGRect(x: 0, y: 0, width: side, height: side)
                dot.position = CGPoint(x: middle.x + CGFloat(index - 1) * (side + gap), y: middle.y)
                dot.cornerRadius = side / 2
                dot.backgroundColor = color.cgColor
                dot.opacity = 0.5
                return dot
            }
        case let .breath(radius, color):
            let plate = CALayer()
            plate.frame = bounds
            plate.cornerRadius = min(radius, bounds.height / 2)
            plate.backgroundColor = color.cgColor
            return [plate]
        }
    }

    private func start(_ loop: Loop) {
        switch loop {
        case .ring:
            let spin = CABasicAnimation(keyPath: "transform.rotation.z")
            spin.fromValue = 0
            spin.toValue = 2 * Double.pi
            parts.first?.add(endless(spin, 1), forKey: "loop")
        case .dots:
            for (index, dot) in parts.enumerated() {
                let light = CAKeyframeAnimation(keyPath: "opacity")
                light.values = [0.28, 0.9, 0.28, 0.28]
                light.keyTimes = [0, 0.3, 0.6, 1]
                let rise = CAKeyframeAnimation(keyPath: "transform.translation.y")
                rise.values = [0, -3, 0, 0]
                rise.keyTimes = light.keyTimes
                for (key, part) in [("light", light), ("rise", rise)] {
                    part.timingFunctions = Array(repeating: CAMediaTimingFunction(name: .easeInEaseOut), count: 3)
                    dot.add(endless(part, 1.2, behind: Double(index) * 0.15), forKey: key)
                }
            }
        case .breath:
            let fade = CABasicAnimation(keyPath: "opacity")
            fade.fromValue = 1
            fade.toValue = 0.45
            fade.autoreverses = true
            fade.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
            parts.first?.add(endless(fade, 0.9, whole: 1.8), forKey: "loop")
        }
    }

    /// 언제 나타났든 같은 박자로 돈다. 여러 고리가 어긋나 보이지 않는다.
    private func endless<A: CAAnimation>(_ part: A, _ seconds: Double, whole: Double? = nil, behind: Double = 0) -> A {
        part.duration = seconds
        part.repeatCount = .infinity
        part.isRemovedOnCompletion = false
        let period = whole ?? seconds
        part.timeOffset = (CACurrentMediaTime() - behind).truncatingRemainder(dividingBy: period)
        return part
    }
}
