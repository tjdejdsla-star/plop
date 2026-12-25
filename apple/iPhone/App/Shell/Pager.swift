import PlopDesign
import PlopScreens
import PlopWater
import SwiftUI

/// 첫 화면 넷. 고른 화면이 보던 화면의 바로 옆에 붙어 함께 밀려 들어오고, 손가락으로도 넘긴다.
/// 화면이 무거워도 밀리는 움직임은 끊기지 않게, 옮기는 일은 화면을 다시 그리지 않는 UIKit 에 맡긴다.
struct Pager: UIViewControllerRepresentable {
    let chosen: Paths.Tab
    /// 아래 탭이 안전한 자리 위로 차지하는 높이.
    let room: CGFloat
    let slide: Slide
    /// 서랍에서 고른 화면이 이 자리를 차지하고 있다.
    let isStowed: Bool
    let pick: (Paths.Tab) -> Void
    /// 한 번만 부른다. 그 뒤로 화면은 스스로 바뀐다.
    let page: (Paths.Tab) -> AnyView

    func makeUIViewController(context: Context) -> PagerController {
        PagerController(first: chosen, slide: slide, pick: pick, page: page)
    }

    func updateUIViewController(_ pager: PagerController, context: Context) {
        if pager.additionalSafeAreaInsets.bottom != room { pager.additionalSafeAreaInsets.bottom = room }
        pager.show(chosen, isCalm: context.environment.accessibilityReduceMotion || slide.isCovered)
        pager.stow(isStowed)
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
    private var isStowed = false
    /// 손가락이 띠를 잡은 자리와 지금 자리(칸).
    private var grip: CGFloat?, spot: CGFloat = 0
    /// 물방울이 그려지는 판. 탭을 눌러 옮기면 첫 화면이 밀려도 제자리에 있다.
    private weak var water: UIView?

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
        slide.chosen = shown
        attach(shown)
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
        let isNew = slots[tab] == nil && !slide.isMoving
        line(up: tab)
        // 처음 만든 첫 화면도 떠나 있던 모습에서 시작해야 물방울이 옅게 떠오른다
        if isNew, tab == .home { hosts[tab]?.view.layoutIfNeeded() }
        shown = tab
        slide.chosen = tab
        guard isNew, !isCalm, !isStowed else { return settle(speed: 0, isCalm: isCalm || isStowed) }
        // 새 화면을 짓고 처음 그리는 일이 미는 첫머리에 끼면 툭 튀어 보인다. 옆 칸에 둔 채 다 그려지기를 기다린다
        slide.isMoving = true
        turn += 1
        let mine = turn
        Task { [weak self] in
            await Moment.settled()
            guard let self, mine == turn else { return }
            settle(speed: 0)
        }
    }

    /// 다른 화면이 이 자리에 놓여 있는 동안은 치워 둔다. 보이지 않는 물방울과 쓰는 칸이 함께 돌지 않는다.
    func stow(_ isStowed: Bool) {
        guard self.isStowed != isStowed else { return }
        self.isStowed = isStowed
        loadViewIfNeeded()
        if isStowed { detach(shown) } else { attach(shown) }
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

    /// 탭을 눌러 옮길 때는 첫 화면이 밀린 만큼 물방울을 되밀어 제자리에 둔다. place 는 띠가 지금 놓인 자리.
    private func still(at place: CGFloat) {
        guard let slot = slots[.home], let host = hosts[.home] else { return }
        // 옆 화면이 물방울을 가리지 않는다
        strip.bringSubviewToFront(host.view)
        water = water ?? host.view.waterPane
        water?.layer.removeAllAnimations()
        water?.transform = CGAffineTransform(translationX: -(CGFloat(slot) * width + place), y: 0)
    }

    /// 손가락으로 밀 때는 물방울이 첫 화면에 붙어 함께 밀린다.
    private func free() {
        water?.layer.removeAllAnimations()
        water?.transform = .identity
    }

    /// 고른 화면이 가운데 오게 띠를 옮긴다. speed 는 손을 뗄 때의 빠르기(초마다 pt).
    private func settle(speed: CGFloat, isCalm: Bool = false, isDropped: Bool = false) {
        turn += 1
        let mine = turn, goal = resting
        slide.isMoving = true
        let done = { [weak self] in
            guard let self, mine == turn else { return }
            tidy()
        }
        guard !isCalm else {
            strip.transform = goal
            return done()
        }
        let now = strip.layer.presentation()?.affineTransform().tx ?? strip.transform.tx, left = goal.tx - now
        if !isDropped { still(at: now) }
        UIView.animate(
            springDuration: 0.35, bounce: 0, initialSpringVelocity: abs(left) > 1 ? speed / left : 0, delay: 0,
            options: [.allowUserInteraction, .beginFromCurrentState]
        ) {
            self.strip.transform = goal
            self.water?.transform = .identity
        } completion: { _ in done() }
    }

    /// 멈춘 뒤에는 보이는 화면만 띠에 남긴다.
    private func tidy() {
        for tab in slots.keys where tab != shown { detach(tab) }
        slots = [shown: 0]
        strip.transform = .identity
        water?.transform = .identity
        place(shown)
        slide.isMoving = false
    }

    // MARK: 손짓

    func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        guard let pan = gesture as? UIPanGestureRecognizer, !isStowed else { return false }
        let speed = pan.velocity(in: view), start = pan.location(in: view)
        guard abs(speed.x) > abs(speed.y) * 1.3 else { return false }
        // 왼쪽에서 오른쪽으로 미는 것은 서랍의 손짓이다
        if speed.x > 0, start.x < width * DrawerPan.side { return false }
        return !view.holdsSide(at: start, rightward: speed.x > 0)
    }

    @objc private func drag(_ pan: UIPanGestureRecognizer) {
        switch pan.state {
        case .began: grab()
        case .changed: pull(by: pan.translation(in: view).x / width)
        case .ended: drop(speed: -pan.velocity(in: view).x / width)
        case .cancelled, .failed: drop(speed: 0)
        default: break
        }
    }

    /// 옮겨 가던 중이면 그 자리에서 잡는다. 빠르게 두 번 넘길 때 두 번째 손짓이 버려지지 않는다.
    private func grab() {
        let now = strip.layer.presentation()?.affineTransform().tx ?? strip.transform.tx
        turn += 1
        strip.layer.removeAllAnimations()
        strip.transform = CGAffineTransform(translationX: now, y: 0)
        spot = -now / width
        grip = spot
        slide.isMoving = true
        free()
    }

    private func pull(by moved: CGFloat) {
        guard let grip else { return }
        let home = CGFloat(slots[shown] ?? 0)
        var now = grip - moved
        // 옆에 화면이 없으면 조금만 따라온다
        let next = now == home ? nil : neighbor(now > home)
        if next == nil { now = home + (now - home) * 0.3 }
        spot = min(home + 1, max(home - 1, now))
        strip.transform = CGAffineTransform(translationX: -spot * width, y: 0)
        if let next { slide.pulled = Slide.Pulled(toward: next, part: abs(spot - home)) }
    }

    /// 튕겼으면 그 방향으로, 아니면 반을 넘겼을 때 넘어간다. speed 는 초마다 화면 몇 장.
    private func drop(speed: CGFloat) {
        guard let grip else { return }
        self.grip = nil
        let home = CGFloat(slots[shown] ?? 0), isFlick = abs(speed) > 0.6
        let leaves = isFlick ? (spot - grip) * speed >= 0 : abs(spot - home) > 0.5
        let next = leaves ? neighbor(isFlick ? speed > 0 : spot > home) : nil
        if let next { (shown, slide.chosen) = (next, next) }
        slide.speed = speed
        settle(speed: -speed * width, isDropped: true)
        if let next { pick(next) }
        slide.pulled = nil
    }

    /// 바로 옆 칸의 화면. 비어 있으면 옆 탭의 화면을 놓는다.
    private func neighbor(_ isRight: Bool) -> Paths.Tab? {
        let at = (slots[shown] ?? 0) + (isRight ? 1 : -1)
        if let there = slots.first(where: { $0.value == at })?.key { return there }
        guard let next = shown.beside(isRight), slots[next] == nil else { return nil }
        slots[next] = at
        attach(next)
        return next
    }
}

/// 화면이 그려지는 때.
private final class Moment: NSObject {
    private var link: CADisplayLink?
    private var wake: CheckedContinuation<Void, Never>?

    /// 한 장이 제때 올 때까지. 오래 걸려도 다섯 장을 넘기지 않는다.
    static func settled() async {
        var last = CACurrentMediaTime()
        for _ in 0..<5 {
            await Moment().next()
            let now = CACurrentMediaTime()
            if now - last < 0.02 { return }
            last = now
        }
    }

    private func next() async {
        await withCheckedContinuation { wake in
            self.wake = wake
            link = CADisplayLink(target: self, selector: #selector(drawn))
            link?.add(to: .main, forMode: .common)
        }
    }

    @objc private func drawn() {
        link?.invalidate()
        link = nil
        wake?.resume()
        wake = nil
    }
}

extension Paths.Tab {
    var order: Int { Self.allCases.firstIndex(of: self) ?? 0 }

    /// 오른쪽이나 왼쪽 옆의 탭.
    func beside(_ right: Bool) -> Paths.Tab? {
        let spot = order + (right ? 1 : -1)
        return Self.allCases.indices.contains(spot) ? Self.allCases[spot] : nil
    }
}
