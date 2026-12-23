#if os(iOS)
import PlopDesign
import QuartzCore
import SwiftUI
import UIKit

/// Mac 화면을 담은 유리.
struct FarGlass: UIViewRepresentable {
    let sight: Far.Sight
    /// 단추에 가려지는 위아래
    let above: CGFloat
    let below: CGFloat

    func makeUIView(context: Context) -> FarPad { FarPad(sight) }
    func updateUIView(_ pad: FarPad, context: Context) {
        pad.above = above
        pad.below = below
        pad.setNeedsLayout()
    }
}

/// 조각을 층마다 끼우고, 손가락이 하는 것을 Mac 의 마우스로 옮긴다. 화면 읽기에서는 단추들로만 다룬다.
final class FarPad: UIView, Far.Pane {
    var above: CGFloat = 0
    var below: CGFloat = 0
    private let sight: Far.Sight
    private let input: TermInput
    private let world = CALayer()
    private let arrow = CALayer()
    private var tiles: [Int: CALayer] = [:]
    private var camera = Far.Camera()
    private var fingers = Far.Fingers()
    private var names: [ObjectIdentifier: Int] = [:]
    private var waiting: Task<Void, Never>?
    /// Mac 커서의 자리와, 그 모양에서 가리키는 점
    private var spot = CGPoint.zero
    private var hot = CGPoint.zero
    private var held: Far.Hand.Buttons = []
    private var pointed: CGPoint?
    /// 자리가 잡히면 크게 보일 곳. 화면이 열리는 동안에는 유리의 크기를 아직 모른다
    private var aim: CGRect?
    /// 아직 한 칸이 되지 않은 구르기
    private var rolled = CGPoint.zero
    private var glide: CADisplayLink?
    private var speed = CGPoint.zero
    private var isPanning = false
    private let thud = UIImpactFeedbackGenerator(style: .medium)

    init(_ sight: Far.Sight) {
        self.sight = sight
        input = TermInput(sight)
        super.init(frame: .zero)
        backgroundColor = .black
        clipsToBounds = true
        isMultipleTouchEnabled = true
        isAccessibilityElement = true
        accessibilityLabel = say("Mac 화면")
        accessibilityTraits = .allowsDirectInteraction
        world.anchorPoint = .zero
        world.masksToBounds = true
        arrow.zPosition = 1
        arrow.anchorPoint = .zero
        arrow.magnificationFilter = .nearest
        world.addSublayer(arrow)
        layer.addSublayer(world)
        addSubview(input)
        sight.glass = self
        cursor(nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        camera.fit(CGRect(x: 0, y: above, width: bounds.width, height: max(1, bounds.height - above - below)))
        place()
        if let aim { look(at: aim) }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stopGlide() }
    }

    // MARK: 그림

    func use(_ size: CGSize, _ new: [Far.Tile]) {
        guard size.width > 0 else { return }
        tiles.values.forEach { $0.removeFromSuperlayer() }
        tiles = [:]
        camera.use(size)
        still { world.bounds = CGRect(origin: .zero, size: size) }
        spot = CGPoint(x: size.width / 2, y: size.height / 2)
        pointed = nil
        draw(new)
        place()
    }

    func draw(_ new: [Far.Tile]) {
        still {
            for tile in new {
                let layer = tiles[tile.at] ?? make(tile)
                layer.contents = tile.surface
            }
        }
    }

    private func make(_ tile: Far.Tile) -> CALayer {
        let layer = CALayer()
        layer.frame = CGRect(x: tile.box.x, y: tile.box.y, width: tile.box.width, height: tile.box.height)
        layer.isOpaque = true
        layer.minificationFilter = .trilinear
        world.addSublayer(layer)
        tiles[tile.at] = layer
        return layer
    }

    /// Mac 이 모양을 주지 않으면 커서가 어디 있는지 알 수 있게 동그라미를 둔다.
    func cursor(_ cursor: Far.Cursor?) {
        still {
            if let cursor, let image = cursor.image {
                arrow.contents = image
                arrow.bounds.size = CGSize(width: cursor.width, height: cursor.height)
                (hot, arrow.cornerRadius, arrow.borderWidth, arrow.backgroundColor) = (CGPoint(x: cursor.x, y: cursor.y), 0, 0, nil)
            } else {
                arrow.contents = nil
                arrow.bounds.size = CGSize(width: 18, height: 18)
                (hot, arrow.cornerRadius, arrow.borderWidth) = (CGPoint(x: 9, y: 9), 9, 2)
                arrow.borderColor = UIColor.white.cgColor
                arrow.backgroundColor = UIColor.black.withAlphaComponent(0.35).cgColor
            }
        }
        place()
    }

    func show(_ part: CGRect?) {
        camera.show(part ?? CGRect(origin: .zero, size: camera.world))
        place()
    }

    func look(at spot: CGRect) {
        aim = camera.isReady ? nil : spot
        guard aim == nil else { return }
        camera.look(at: spot)
        point(CGPoint(x: spot.midX, y: spot.midY))
    }

    func setTyping(_ isOn: Bool) { _ = isOn ? input.becomeFirstResponder() : input.resignFirstResponder() }

    private func still(_ act: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        act()
        CATransaction.commit()
    }

    private func place() {
        still {
            world.position = camera.origin
            world.setAffineTransform(CGAffineTransform(scaleX: camera.scale, y: camera.scale))
            // 멀리서 보면 커서가 점이 된다. 손가락으로 찾을 수 있을 만큼은 크게
            let size = max(1, 0.62 / max(camera.scale, 0.01))
            arrow.setAffineTransform(CGAffineTransform(scaleX: size, y: size))
            arrow.position = CGPoint(x: spot.x - hot.x * size, y: spot.y - hot.y * size)
        }
    }

    // MARK: 마우스

    private func point(_ spot: CGPoint) {
        self.spot = CGPoint(x: min(max(spot.x, 0), camera.world.width - 1), y: min(max(spot.y, 0), camera.world.height - 1))
        let here = CGPoint(x: self.spot.x.rounded(), y: self.spot.y.rounded())
        if here != pointed { sight.hand?.point(here, held) }
        pointed = here
        place()
    }

    private func press(_ button: Far.Hand.Buttons, times: Int = 1) {
        thud.impactOccurred(intensity: 0.6)
        for _ in 0..<times {
            sight.hand?.point(spot, button)
            sight.hand?.point(spot)
        }
    }

    /// 단추로 하는 것: 오른쪽 누르기와 두 번 누르기. 커서가 있는 자리에서.
    func rightClick() { press(.right) }
    func doubleClick() { press(.left, times: 2) }

    func zoom(_ by: CGFloat) {
        camera.zoom(by, at: camera.point(of: spot))
        place()
    }

    private func roll(_ by: CGPoint) {
        let step: CGFloat = 20
        rolled = CGPoint(x: rolled.x + by.x, y: rolled.y + by.y)
        func turn(_ value: inout CGFloat, _ less: Far.Hand.Buttons, _ more: Far.Hand.Buttons) {
            for _ in 0..<min(Int(abs(value) / step), 12) { sight.hand?.point(spot, value < 0 ? less : more); sight.hand?.point(spot) }
            value = value.truncatingRemainder(dividingBy: step)
        }
        turn(&rolled.y, .down, .up)
        turn(&rolled.x, .after, .before)
    }

    // MARK: 손가락

    private func act(_ all: [Far.Fingers.Act]) {
        let isPad = sight.way == .pad
        for one in all {
            switch one {
            case .tap(let at):
                if !isPad { point(camera.spot(at: at)) }
                press(.left)
            case .tapTwo(let at), .letGo(let at):
                if !isPad { point(camera.spot(at: at)) }
                press(.right)
            case .slide(_, let by):
                if isPad { nudge(by) } else if camera.isWide { move(by) } else { roll(by) }
            case .hold(let at):
                if !isPad { point(camera.spot(at: at)) }
                thud.impactOccurred()
            case .grab(let at):
                if !isPad { point(camera.spot(at: at)) }
                held = .left
                sight.hand?.point(spot, held)
            case .drag(let at, let by): if isPad { nudge(by) } else { point(camera.spot(at: at)) }
            case .drop:
                held = []
                sight.hand?.point(spot)
            case .scroll(_, let by): roll(by)
            case .pinch(let wide, let at, let by):
                camera.zoom(wide, at: at)
                move(by)
            case .fling(let speed, let fingers): glideOn(speed, fingers)
            }
        }
    }

    /// 터치패드처럼: 천천히 밀면 자세히, 빨리 밀면 멀리.
    private func nudge(_ by: CGPoint) {
        let gain = 1.1 + min(hypot(by.x, by.y) / 14, 1.6)
        point(CGPoint(x: spot.x + by.x * gain / camera.scale, y: spot.y + by.y * gain / camera.scale))
        camera.follow(spot)
        place()
    }

    private func move(_ by: CGPoint) {
        camera.pan(by)
        place()
    }

    private var now: TimeInterval { CACurrentMediaTime() }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        stopGlide()
        for touch in touches {
            let name = (0...).first { !names.values.contains($0) } ?? 0
            names[ObjectIdentifier(touch)] = name
            act(fingers.down(name, touch.location(in: self), now))
        }
        waiting?.cancel()
        waiting = Task { [weak self] in
            try? await Task.sleep(for: .seconds(Far.Fingers.long))
            guard let self, !Task.isCancelled else { return }
            act(fingers.wait())
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        let all = touches.compactMap { touch in names[ObjectIdentifier(touch)].map { ($0, touch.location(in: self)) } }
        act(fingers.move(Dictionary(all) { $1 }, now))
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { lift(touches, isLost: false) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { lift(touches, isLost: true) }

    private func lift(_ touches: Set<UITouch>, isLost: Bool) {
        waiting?.cancel()
        for touch in touches {
            if let name = names.removeValue(forKey: ObjectIdentifier(touch)) { act(fingers.up(name, now, isLost: isLost)) }
        }
    }

    // MARK: 미끄러지기

    /// 터치패드의 커서는 미끄러지지 않는다. 구르기와 화면 옮기기만.
    private func glideOn(_ speed: CGPoint, _ fingers: Int) {
        guard sight.way == .direct || fingers == 2 else { return }
        (self.speed, isPanning) = (speed, fingers == 1 && camera.isWide)
        let link = CADisplayLink(target: Weak(self), selector: #selector(Weak.tick))
        link.add(to: .main, forMode: .common)
        glide = link
    }

    private func stopGlide() {
        glide?.invalidate()
        glide = nil
    }

    fileprivate func tick(_ link: CADisplayLink) {
        let time = link.targetTimestamp - link.timestamp
        let by = CGPoint(x: speed.x * time, y: speed.y * time)
        if isPanning { move(by) } else { roll(by) }
        let less = pow(0.04, time)
        speed = CGPoint(x: speed.x * less, y: speed.y * less)
        if hypot(speed.x, speed.y) < 30 { stopGlide() }
    }

    private final class Weak: NSObject {
        weak var pad: FarPad?
        init(_ pad: FarPad) { self.pad = pad }
        @objc func tick(_ link: CADisplayLink) { if let pad { pad.tick(link) } else { link.invalidate() } }
    }
}

extension Far.Sight: Typist {
    var wantsRaw: Bool { !mods.isEmpty }
}
#endif
