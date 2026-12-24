import PlopDesign
import PlopScreens
import SwiftUI

/// 첫 화면 넷. 고른 화면이 보던 화면의 바로 옆에 붙어 함께 밀려 들어오고, 손가락으로도 넘긴다.
/// 화면이 무거워도 밀리는 움직임은 끊기지 않게, 옮기는 일은 화면을 다시 그리지 않는 UIKit 에 맡긴다.
struct Pager: UIViewControllerRepresentable {
    let chosen: Paths.Tab
    /// 아래 탭이 안전한 자리 위로 차지하는 높이.
    let room: CGFloat
    let slide: Slide
    let pick: (Paths.Tab) -> Void
    /// 한 번만 부른다. 그 뒤로 화면은 스스로 바뀐다.
    let page: (Paths.Tab) -> AnyView

    func makeUIViewController(context: Context) -> PagerController {
        PagerController(first: chosen, slide: slide, pick: pick, page: page)
    }

    func updateUIViewController(_ pager: PagerController, context: Context) {
        if pager.additionalSafeAreaInsets.bottom != room { pager.additionalSafeAreaInsets.bottom = room }
        pager.show(chosen, isCalm: context.environment.accessibilityReduceMotion || slide.isCovered)
    }
}

final class PagerController: UIViewController, UIGestureRecognizerDelegate {
    private let slide: Slide
    private let pick: (Paths.Tab) -> Void
    private let page: (Paths.Tab) -> AnyView
    /// 화면들이 한 줄로 붙어 있는 띠. 이것 하나만 움직인다.
    private let strip = UIView()
    private var hosts: [Paths.Tab: UIHostingController<AnyView>] = [:]
    /// 띠에서 화면이 놓인 칸. 띠에 없는 화면은 적지 않는다.
    private var slots: [Paths.Tab: Int]
    private var shown: Paths.Tab
    /// 몇 번째 옮김인지. 옮기던 중에 다시 옮기면 앞의 것은 뒷정리를 하지 않는다.
    private var turn = 0
    private var pull: (neighbor: Paths.Tab, from: CGFloat)?

    /// 서랍을 여는 손짓이 시작되는 왼쪽 자리. 화면 너비에 대한 비율이다.
    private static let drawerSide: CGFloat = 0.36

    init(first: Paths.Tab, slide: Slide, pick: @escaping (Paths.Tab) -> Void, page: @escaping (Paths.Tab) -> AnyView) {
        (self.slide, self.pick, self.page) = (slide, pick, page)
        shown = first
        slots = [first: 0]
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.clipsToBounds = true
        view.addSubview(strip)
        let pan = UIPanGestureRecognizer(target: self, action: #selector(drag))
        pan.maximumNumberOfTouches = 1
        pan.delegate = self
        view.addGestureRecognizer(pan)
        attach(shown)
        slide.resting = shown
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        guard strip.bounds.size != view.bounds.size else { return }
        strip.transform = .identity
        strip.frame = view.bounds
        for tab in slots.keys { place(tab) }
        strip.transform = resting
    }

    func show(_ tab: Paths.Tab, isCalm: Bool) {
        guard tab != shown else { return }
        line(up: tab)
        shown = tab
        settle(speed: 0, isCalm: isCalm)
    }

    // MARK: 띠

    private var width: CGFloat { max(view.bounds.width, 1) }
    private var resting: CGAffineTransform { CGAffineTransform(translationX: -CGFloat(slots[shown] ?? 0) * width, y: 0) }

    private func attach(_ tab: Paths.Tab) {
        let host = hosts[tab] ?? UIHostingController(rootView: page(tab))
        if hosts[tab] == nil {
            host.view.backgroundColor = .clear
            hosts[tab] = host
        }
        guard host.parent == nil else { return }
        addChild(host)
        strip.addSubview(host.view)
        place(tab)
        host.didMove(toParent: self)
    }

    private func detach(_ tab: Paths.Tab) {
        guard let host = hosts[tab], host.parent != nil else { return }
        host.willMove(toParent: nil)
        host.view.removeFromSuperview()
        host.removeFromParent()
    }

    private func place(_ tab: Paths.Tab) {
        hosts[tab]?.view.frame = strip.bounds.offsetBy(dx: CGFloat(slots[tab] ?? 0) * width, dy: 0)
    }

    /// 새 화면을 띠의 끝에 붙인다. 사이에 있는 탭은 건너뛴다.
    private func line(up tab: Paths.Tab) {
        guard slots[tab] == nil else { return }
        let taken = slots.values
        slots[tab] = tab.order > shown.order ? (taken.max() ?? 0) + 1 : (taken.min() ?? 0) - 1
        attach(tab)
    }

    /// 고른 화면이 가운데 오게 띠를 옮긴다. speed 는 손을 뗄 때의 빠르기(초마다 pt).
    private func settle(speed: CGFloat, isCalm: Bool = false) {
        turn += 1
        let mine = turn, goal = resting
        slide.resting = nil
        let done = { [weak self] in
            guard let self, mine == turn else { return }
            tidy()
        }
        guard !isCalm else {
            strip.transform = goal
            return done()
        }
        let left = goal.tx - (strip.layer.presentation()?.affineTransform().tx ?? strip.transform.tx)
        UIView.animate(
            springDuration: 0.35, bounce: 0, initialSpringVelocity: abs(left) > 1 ? speed / left : 0, delay: 0,
            options: [.allowUserInteraction, .beginFromCurrentState]
        ) { self.strip.transform = goal } completion: { _ in done() }
    }

    /// 멈춘 뒤에는 보이는 화면만 띠에 남긴다.
    private func tidy() {
        for tab in slots.keys where tab != shown { detach(tab) }
        slots = [shown: 0]
        strip.transform = .identity
        place(shown)
        slide.resting = shown
    }

    // MARK: 손짓

    func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        guard let pan = gesture as? UIPanGestureRecognizer, slots.count == 1 else { return false }
        let speed = pan.velocity(in: view), start = pan.location(in: view)
        guard abs(speed.x) > abs(speed.y) * 1.3, shown.beside(speed.x < 0) != nil else { return false }
        if speed.x > 0, start.x < width * Self.drawerSide { return false }
        return !isHeld(at: start, rightward: speed.x > 0)
    }

    /// 손가락 밑에 스스로 옆으로 움직이는 것이 있는지.
    private func isHeld(at point: CGPoint, rightward: Bool) -> Bool {
        var under = view.hitTest(point, with: nil)
        while let one = under, one !== view {
            if let roll = one as? UIScrollView, roll.contentSize.width > roll.bounds.width + 1 {
                let isAtEnd = rightward ? roll.contentOffset.x <= 0 : roll.contentOffset.x >= roll.contentSize.width - roll.bounds.width
                if !isAtEnd { return true }
            }
            under = one.superview
        }
        return hosts[shown]?.view.hasWall(at: point, from: view) == true
    }

    @objc private func drag(_ pan: UIPanGestureRecognizer) {
        let moved = pan.translation(in: view).x
        switch pan.state {
        case .began:
            guard let next = shown.beside(pan.velocity(in: view).x < 0) else { return }
            line(up: next)
            pull = (next, strip.transform.tx)
            slide.resting = nil
        case .changed:
            guard let pull else { return }
            let reach = next(pull.neighbor) ? min(0, max(-width, moved)) : max(0, min(width, moved))
            strip.transform = CGAffineTransform(translationX: pull.from + reach, y: 0)
            slide.pulled = Slide.Pulled(toward: pull.neighbor, part: abs(reach) / width)
        case .ended, .cancelled, .failed:
            guard let pull else { return }
            self.pull = nil
            let speed = pan.velocity(in: view).x
            let far = moved + speed * 0.15
            let passes = pan.state == .ended && (next(pull.neighbor) ? far < -width * 0.42 : far > width * 0.42)
            if passes { shown = pull.neighbor }
            settle(speed: speed)
            if passes { pick(pull.neighbor) }
            slide.pulled = nil
        default: break
        }
    }

    private func next(_ tab: Paths.Tab) -> Bool { tab.order > shown.order }
}

extension Paths.Tab {
    var order: Int { Self.allCases.firstIndex(of: self) ?? 0 }

    /// 오른쪽이나 왼쪽 옆의 탭.
    func beside(_ right: Bool) -> Paths.Tab? {
        let spot = order + (right ? 1 : -1)
        return Self.allCases.indices.contains(spot) ? Self.allCases[spot] : nil
    }
}

private extension UIView {
    func hasWall(at point: CGPoint, from root: UIView) -> Bool {
        guard !isHidden else { return false }
        if self is SwipeWall.Wall, bounds.contains(convert(point, from: root)) { return true }
        return subviews.contains { $0.hasWall(at: point, from: root) }
    }
}
