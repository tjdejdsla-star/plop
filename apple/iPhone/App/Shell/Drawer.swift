import PlopDesign
import PlopScreens
import SwiftUI

/// 서랍이 얼마나 열려 있는지. 손가락과 용수철은 이 값만 움직이고, 보이는 것은 모두 여기서 셈한다.
/// 장마다 바뀌는 값은 작은 조각들만 읽는다. 서랍의 내용과 그 밑의 화면은 다시 그려지지 않는다.
@Observable final class Drawer {
    /// 0 이면 닫힘, 1 이면 열림.
    private(set) var part: CGFloat = 0
    /// 다 열린 뒤에 더 당긴 거리(pt). 놓으면 돌아온다.
    private(set) var over: CGFloat = 0
    private(set) var isOpen = false
    /// 열려 있거나 손가락이 끄는 중. 닫히기 시작하면 바로 거짓이라 첫 화면의 물방울이 그때부터 맺힌다.
    private(set) var isAway = false
    /// 화면에 조금이라도 보인다.
    private(set) var isShown = false
    /// 용수철이 가는 중.
    private(set) var isMoving = false
    /// 손끝의 톡이 필요할 때마다 는다: 여닫힐 때, 끌다가 가운데를 넘을 때.
    private(set) var ticks = 0
    /// 밖에서 연 스레드의 프로젝트. 서랍이 이것을 펼쳐 보인다.
    var lead: String?
    @ObservationIgnored var isCalm = false
    @ObservationIgnored private var speed: CGFloat = 0
    @ObservationIgnored private var overSpeed: CGFloat = 0
    @ObservationIgnored private var hold: (part: CGFloat, isPast: Bool)?

    init(isOpen: Bool = false) {
        guard isOpen else { return }
        (part, self.isOpen, isAway, isShown) = (1, true, true, true)
    }

    func open() { go(to: true, speed: 0) }

    /// 움직임 없이 열린 채로 둔다.
    func settle() {
        (part, over, speed, overSpeed, hold) = (1, 0, 0, 0, nil)
        (isOpen, isAway, isShown, isMoving) = (true, true, true, false)
    }

    func close() {
        lead = nil
        go(to: false, speed: 0)
    }

    /// 새 화면이 서랍 밑에 다 놓인 뒤에 물러난다.
    func close(after act: () -> Void) {
        act()
        Task {
            try? await Task.sleep(for: .milliseconds(34))
            close()
        }
    }

    // MARK: 손가락

    func grab() {
        hold = (part, part > 0.5)
        (isMoving, isAway, isShown) = (false, true, true)
        (speed, overSpeed) = (0, 0)
    }

    /// moved 는 다 여는 거리(span)에 대한 비율.
    func pull(_ moved: CGFloat, span: CGFloat) {
        guard let hold else { return }
        let raw = hold.part + moved
        part = min(1, max(0, raw))
        over = Self.stretch((raw - 1) * span)
        guard (part > 0.5) != hold.isPast, abs(part - 0.5) > 0.025 else { return }
        self.hold?.isPast = part > 0.5
        ticks += 1
    }

    /// 빠르게 튕겼으면 그 방향으로, 아니면 조금 더 나아갈 자리를 보고 정한다. pace 는 초마다 pt.
    func drop(pace: CGFloat, span: CGFloat) {
        guard hold != nil else { return }
        let ahead = part + min(0.4, max(-0.4, pace * 0.16 / span))
        go(to: abs(pace) > 760 ? pace > 0 : ahead > 0.5, speed: pace / span)
    }

    /// 끝을 넘겨 당기면 갈수록 덜 따라온다.
    private static func stretch(_ far: CGFloat) -> CGFloat { far <= 0 ? 0 : 160 * (1 - 1 / (far * 0.55 / 160 + 1)) }

    // MARK: 용수철

    private func go(to open: Bool, speed: CGFloat) {
        hold = nil
        let left = (open ? 1 : 0) - part
        self.speed = min(16 * abs(left), max(-16 * abs(left), speed))
        if open != isOpen { ticks += 1 }
        (isOpen, isAway) = (open, open)
        if isCalm {
            isShown = true
            return withAnimation(.easeOut(duration: 0.16)) { (part, over) = (open ? 1 : 0, 0) } completion: { [self] in isShown = isOpen || isAway }
        }
        (isShown, isMoving) = (true, true)
    }

    func step(_ time: TimeInterval) {
        guard isMoving else { return }
        let goal: CGFloat = isOpen ? 1 : 0, steps = max(1, Int((time * 480).rounded())), tick = CGFloat(time) / CGFloat(steps)
        for _ in 0..<steps {
            speed += (420 * (goal - part) - 41 * speed) * tick
            part += speed * tick
            overSpeed += (-503 * over - 44.9 * overSpeed) * tick
            over += overSpeed * tick
        }
        guard abs(goal - part) < 0.0008, abs(speed) < 0.02, abs(over) < 0.2 else { return }
        (part, over, speed, overSpeed) = (goal, 0, 0, 0)
        (isMoving, isShown) = (false, isOpen)
    }
}

/// 첫 화면들 위에 얹힌 서랍. 내용은 미리 놓아두고 짙기와 자리만 움직인다.
struct DrawerLayer: View {
    let drawer: Drawer
    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        GeometryReader { space in
            // 펼친 아이폰에서는 화면의 열에 넷쯤만 쓴다
            let width = space.size.width, column = width < 600 ? min(420, width) : min(420, max(350, width * 0.42)), slip = isCalm ? 0 : min(142, column * 0.31)
            ZStack(alignment: .bottomLeading) {
                Mist(drawer: drawer).ignoresSafeArea()
                VStack(spacing: 0) {
                    DrawerList(isShown: drawer.isAway, lead: drawer.lead).dynamicTypeSize(...DynamicTypeSize.accessibility2).modifier(Rise(drawer: drawer, from: 0.47, over: 0.44, slip: slip))
                    foot.modifier(Rise(drawer: drawer, from: 0.74, over: 0.23, slip: 0))
                }
                .frame(width: column)
            }
            .contentShape(Rectangle())
            // 넓은 화면에서 서랍의 옆을 누르면 닫힌다
            .onTapGesture { if $0.x > column { drawer.close() } }
        }
        .allowsHitTesting(drawer.isOpen)
        .accessibilityElement(children: .contain)
        .accessibilityHidden(!drawer.isOpen)
        // 밑의 화면은 가려 두어도 쌓인 화면(NavigationStack) 속 단추가 읽힌다
        .accessibilityAddTraits(drawer.isOpen ? .isModal : [])
        .accessibilityAction(.escape) { drawer.close() }
        .onFrame(drawer.isMoving) { drawer.step($0.step) }
        .feel(drawer.ticks)
        .onChange(of: isCalm, initial: true) { drawer.isCalm = isCalm }
    }

    /// 유리 위의 단추는 가려 두어도 화면을 읽어 주는 쪽에 남는다. 닫혀 있는 동안은 자리만 둔다.
    @ViewBuilder private var foot: some View {
        if drawer.isShown { DrawerFoot() } else { Color.clear.frame(height: DrawerFoot.height) }
    }
}

/// 열리는 만큼 옅게 나타나며 제자리로 미끄러져 온다.
private struct Rise: ViewModifier {
    let drawer: Drawer
    /// 나타나기 시작하는 때와 다 나타날 때까지.
    let from: CGFloat, over: CGFloat
    /// 왼쪽에 비켜서 있던 거리.
    let slip: CGFloat

    func body(content: Content) -> some View {
        content
            .opacity(soft((drawer.part - from) / over))
            .offset(x: drawer.over - slip * (1 - soft(drawer.part / 0.985)))
    }
}

private nonisolated func soft(_ part: CGFloat) -> CGFloat {
    let part = min(1, max(0, part))
    return part * part * (3 - 2 * part)
}

/// 왼쪽에서 번져 오는 흐림과 옅은 그늘. 밑의 화면은 제자리에 있다.
private struct Mist: View {
    let drawer: Drawer
    @Environment(\.accessibilityReduceMotion) private var isCalm
    @Environment(\.accessibilityReduceTransparency) private var isSolid

    var body: some View {
        if isSolid {
            Tone.page.opacity(drawer.part)
        } else if isCalm {
            Rectangle().fill(.ultraThinMaterial).opacity(drawer.part)
        } else {
            MistPane(part: drawer.part)
        }
    }
}

private struct MistPane: UIViewRepresentable {
    let part: CGFloat

    func makeUIView(context: Context) -> MistView { MistView() }
    func updateUIView(_ view: MistView, context: Context) { view.part = part }
}

/// 흐림을 장마다 새로 만들지 않는다. 가장자리가 옅은 큰 판을 만들어 두고 옮기기만 한다.
private final class MistView: UIView {
    var part: CGFloat = 0 { didSet { if part != oldValue { slide() } } }
    /// 왼쪽 반은 고르게 흐리고 오른쪽 반은 끝으로 갈수록 옅다.
    private let pane = UIVisualEffectView(effect: UIBlurEffect(style: .systemUltraThinMaterial))
    private let shade = Ramp([0.108, 0.05, 0.012, 0], at: [0, 0.36, 0.68, 1])
    /// 또렷한 글과 짙은 흐림이 바로 맞닿지 않게 앞서 가는 옅은 흐림. 움직이는 동안만 있다.
    private let front = UIVisualEffectView(effect: nil)
    private var faint: UIViewPropertyAnimator?
    private var fitted = CGSize.zero

    init() {
        super.init(frame: .zero)
        clipsToBounds = true
        isUserInteractionEnabled = false
        (pane.isHidden, front.isHidden) = (true, true)
        pane.contentView.addSubview(shade)
        addSubview(front)
        addSubview(pane)
        shade.tone = tone
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (view: MistView, _: UITraitCollection) in view.shade.tone = view.tone }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    private var tone: UIColor { traitCollection.userInterfaceStyle == .dark ? .white : .black }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.size != fitted, bounds.width > 0 else { return }
        fitted = bounds.size
        let (width, height) = (bounds.width, bounds.height)
        pane.bounds = CGRect(x: 0, y: 0, width: width * 2, height: height)
        shade.frame = CGRect(x: 0, y: 0, width: width, height: height)
        // 흐림 판의 가면은 크기가 바뀔 때마다 새로 걸어야 듣는다
        let edge = (0...16).map { CGFloat($0) / 16 }
        pane.mask = Ramp(edge.map { 1 - soft($0) }, at: edge.map { 0.5 + $0 / 2 }, in: pane.bounds)
        front.bounds = CGRect(x: 0, y: 0, width: width * 1.12, height: height)
        front.mask = Ramp([0, 0.5, 1, 1, 0.85, 0.34, 0.04, 0], at: [0, 0.06, 0.16, 0.34, 0.54, 0.78, 0.93, 1], in: front.bounds)
        slide()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        soften()
    }

    private func slide() {
        let part = min(1, max(0, part)), edge = bounds.width * (2.12 * part - 1.12 + 0.13 * sin(part * .pi))
        pane.center = CGPoint(x: edge, y: bounds.midY)
        front.center = CGPoint(x: edge + front.bounds.width / 2, y: bounds.midY)
        pane.isHidden = part == 0
        let isStill = part == 0 || part == 1
        if front.isHidden != isStill {
            front.isHidden = isStill
            soften()
        }
    }

    /// 시스템의 흐림에는 옅은 것이 없다. 나타나는 움직임을 다섯에 하나쯤에서 세워 둔다.
    private func soften() {
        faint?.stopAnimation(true)
        (faint, front.effect) = (nil, nil)
        guard window != nil, !front.isHidden else { return }
        let faint = UIViewPropertyAnimator(duration: 1, curve: .linear) { [front] in front.effect = UIBlurEffect(style: .systemUltraThinMaterial) }
        faint.pauseAnimation()
        faint.fractionComplete = 0.2
        self.faint = faint
    }
}

/// 왼쪽에서 오른쪽으로 짙기가 바뀌는 판.
private final class Ramp: UIView {
    private let parts: [CGFloat]
    var tone = UIColor.black { didSet { paint() } }

    override class var layerClass: AnyClass { CAGradientLayer.self }

    init(_ parts: [CGFloat], at places: [CGFloat], in frame: CGRect = .zero) {
        self.parts = parts
        super.init(frame: frame)
        guard let layer = layer as? CAGradientLayer else { return }
        (layer.startPoint, layer.endPoint) = (CGPoint(x: 0, y: 0.5), CGPoint(x: 1, y: 0.5))
        layer.locations = places.map { NSNumber(value: $0) }
        paint()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    private func paint() { (layer as? CAGradientLayer)?.colors = parts.map { tone.withAlphaComponent($0).cgColor } }
}
