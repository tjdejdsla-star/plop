#if os(iOS)
import PlopDesign
import QuartzCore
import SwiftUI
import UIKit

/// Mac 화면을 담은 유리.
struct FarGlass: UIViewRepresentable {
    let sight: Far.Sight

    func makeUIView(context: Context) -> FarPad { FarPad(sight) }
    func updateUIView(_ pad: FarPad, context: Context) {}
}

extension Far.Sight {
    var pad: FarPad? { glass as? FarPad }
}

/// 조각을 층마다 끼우고, 손가락이 하는 것을 Mac 의 마우스로 옮긴다. 화면 읽기에서는 단추들로만 다룬다.
final class FarPad: UIView, Far.Pane {
    private let sight: Far.Sight
    private let input: TermInput
    private let world = CALayer()
    private let arrow = CALayer()
    /// 길게 눌러 끌 수 있게 되었다는 표시
    private let ring = CALayer()
    private var tiles: [Int: CALayer] = [:]
    private var camera = Far.Camera()
    private var fingers = Far.Fingers()
    private var names: [ObjectIdentifier: Int] = [:]
    private var waiting: Task<Void, Never>?
    /// Mac 커서의 자리와, 그 모양에서 가리키는 점
    private var spot = CGPoint.zero
    private var hot = CGPoint.zero
    private var held: Far.Hand.Buttons = [] { didSet { ring.isHidden = held.isEmpty && !isHolding } }
    private var isHolding = false { didSet { ring.isHidden = held.isEmpty && !isHolding } }
    /// 눌렀다가 아직 떼지 않은 것과, 바로 앞에 톡 친 자리
    private var lifting: Task<Void, Never>?
    private var tapped: (at: CGPoint, when: TimeInterval)?
    /// 이번에 밀기 시작했는지와, 밀어서 화면을 옮기는지
    private var isFresh = true
    private var isPanning = false
    private var slid: TimeInterval = 0
    private var pointed: CGPoint?
    /// 자리가 잡히면 크게 보일 곳. 화면이 열리는 동안에는 유리의 크기를 아직 모른다
    private var aim: CGRect?
    /// 아직 한 칸이 되지 않은 구르기
    private var rolled = CGPoint.zero
    private var glide: CADisplayLink?
    private var speed = CGPoint.zero
    private let thud = UIImpactFeedbackGenerator(style: .medium)

    init(_ sight: Far.Sight) {
        self.sight = sight
        input = TermInput(sight)
        super.init(frame: .zero)
        backgroundColor = UIColor(white: 0.043, alpha: 1)
        clipsToBounds = true
        isMultipleTouchEnabled = true
        isAccessibilityElement = true
        accessibilityLabel = say("Mac 화면")
        accessibilityTraits = .allowsDirectInteraction
        world.anchorPoint = .zero
        world.masksToBounds = true
        arrow.zPosition = 1
        arrow.anchorPoint = .zero
        ring.bounds.size = CGSize(width: 28, height: 28)
        ring.cornerRadius = 14
        ring.borderWidth = 2
        ring.borderColor = UIColor(white: 1, alpha: 0.85).cgColor
        ring.backgroundColor = UIColor(white: 1, alpha: 0.12).cgColor
        ring.isHidden = true
        layer.addSublayer(world)
        layer.addSublayer(ring)
        layer.addSublayer(arrow)
        addSubview(input)
        sight.glass = self
        cursor(nil)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard camera.glass != bounds else { return }
        camera.fit(bounds)
        if camera.isLoose { camera.follow(spot) }
        place()
        if let aim { look(at: aim) }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { stopGlide() }
    }

    // MARK: 그림

    func use(_ size: CGSize, _ parts: [CGRect], _ new: [Far.Tile]) {
        guard size.width > 0 else { return }
        tiles.values.forEach { $0.removeFromSuperlayer() }
        tiles = [:]
        camera.use(size, parts)
        still { world.bounds = CGRect(origin: .zero, size: size) }
        let first = parts.first ?? CGRect(origin: .zero, size: size)
        spot = CGPoint(x: first.midX, y: first.midY)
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

    /// Mac 이 모양을 주지 않으면 화살표를 그린다. 커서는 화면을 키우고 줄여도 크기가 같다.
    func cursor(_ cursor: Far.Cursor?) {
        still {
            if let cursor, let image = cursor.image {
                let part: CGFloat = cursor.height >= 48 ? 0.5 : 0.75
                arrow.contents = image
                arrow.bounds.size = CGSize(width: CGFloat(cursor.width) * part, height: CGFloat(cursor.height) * part)
                hot = CGPoint(x: CGFloat(cursor.x) * part, y: CGFloat(cursor.y) * part)
            } else {
                arrow.contents = Self.plain.cgImage
                arrow.bounds.size = Self.plain.size
                hot = CGPoint(x: 1, y: 1)
            }
        }
        place()
    }

    private static let plain = UIGraphicsImageRenderer(size: CGSize(width: 18, height: 26)).image { _ in
        let path = UIBezierPath()
        path.move(to: CGPoint(x: 1, y: 1))
        for (x, y) in [(1, 20), (6, 15.5), (9.5, 23.5), (12.5, 22), (9, 14.5), (15.5, 14.5)] as [(CGFloat, CGFloat)] { path.addLine(to: CGPoint(x: x, y: y)) }
        path.close()
        UIColor.black.setFill()
        path.fill()
        UIColor.white.setStroke()
        (path.lineWidth, path.lineJoinStyle) = (1.4, .round)
        path.stroke()
    }

    /// 다음 모니터, 또는 모두.
    func next() {
        camera.next(around: spot)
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
            let tip = camera.point(of: spot)
            arrow.position = CGPoint(x: tip.x - hot.x, y: tip.y - hot.y)
            arrow.isHidden = camera.world == .zero
            ring.position = tip
        }
        if sight.look != camera.look { sight.look = camera.look }
    }

    // MARK: 마우스

    private func point(_ spot: CGPoint) {
        self.spot = CGPoint(x: min(max(spot.x, 0), camera.world.width - 1), y: min(max(spot.y, 0), camera.world.height - 1))
        let here = CGPoint(x: self.spot.x.rounded(), y: self.spot.y.rounded())
        if here != pointed { sight.hand?.point(here, held) }
        pointed = here
        place()
    }

    /// 누르고 조금 뒤에 뗀다. 곧바로 떼면 알아채지 못하는 앱이 있다.
    private func press(_ button: Far.Hand.Buttons) {
        if lifting != nil {
            lifting?.cancel()
            sight.hand?.point(spot)
        }
        sight.hand?.point(spot, button)
        lifting = Task { [weak self] in
            try? await Task.sleep(for: .seconds(0.04))
            guard let self, !Task.isCancelled else { return }
            lifting = nil
            sight.hand?.point(spot, held)
        }
    }

    private func pressTwice() {
        press(.left)
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(0.09))
            self?.press(.left)
        }
    }

    /// 단추로 하는 것. 터치패드에서는 커서가 있는 자리에서 바로, 바로 누르기에서는 다음에 톡 칠 자리에서.
    func right() {
        guard sight.way == .direct else {
            stopGlide()
            press(.right)
            return sight.tell(say("오른쪽 눌렀어요"), 1.4)
        }
        arm(.right, say("다음 톡은 오른쪽 누르기"))
    }

    func double() {
        guard sight.way == .direct else {
            stopGlide()
            return pressTwice()
        }
        arm(.double, say("다음 톡은 두 번 누르기"))
    }

    func drag() { arm(.drag, say("다음에 밀면 누른 채 끌기")) }

    private func arm(_ arm: Far.Arm, _ words: String) {
        sight.arm = sight.arm == arm ? nil : arm
        if sight.arm != nil { sight.tell(words) }
    }

    func zoom(_ by: CGFloat) {
        camera.step(by, on: sight.way == .pad ? spot : camera.spot(at: CGPoint(x: bounds.midX, y: bounds.midY)))
        place()
    }

    /// 스크롤 판에서 민 것과, 손을 뗀 빠르기.
    func scroll(_ by: CGPoint) {
        stopGlide()
        roll(by)
    }

    func coast(_ speed: CGPoint) { glideOn(speed) }

    private func roll(_ by: CGPoint) {
        let step: CGFloat = 22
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
            case .tap(let at): tap(at, isPad)
            case .tapTwo(let at), .letGo(let at):
                if !isPad { point(camera.spot(at: at)) }
                isHolding = false
                press(.right)
            case .slide(let at, let by): slide(at, by, isPad)
            case .hold(let at):
                if !isPad { point(camera.spot(at: at)) }
                isHolding = true
                sight.tell(say("누른 채 움직이면 끌기, 그대로 떼면 오른쪽 누르기"), 2.6)
                thud.impactOccurred()
            case .grab(let at): grab(at, isPad)
            case .drag(let at, let by): if isPad { nudge(by) } else { point(camera.spot(at: at)) }
            case .drop:
                (held, isHolding) = ([], false)
                sight.hand?.point(spot)
            case .scroll(let at, let by):
                if isFresh, !isPad { point(camera.spot(at: at)) }
                isFresh = false
                roll(by)
            case .pinch(let wide, let at, let by):
                camera.zoom(wide, at: at)
                move(by)
            case .fling(let speed, let fingers): if fingers == 2 || !isPad && !isPanning { glideOn(speed) }
            }
        }
    }

    private func tap(_ at: CGPoint, _ isPad: Bool) {
        // 바로 누르기에서 거의 같은 자리를 빨리 두 번 치면 커서를 옮기지 않아야 두 번 누른 것이 된다
        let isAgain = tapped.map { now - $0.when < 0.42 && hypot($0.at.x - at.x, $0.at.y - at.y) < 26 } ?? false
        if !isPad, !isAgain || sight.arm != nil { point(camera.spot(at: at)) }
        tapped = (at, now)
        switch sight.arm {
        case .right: press(.right)
        case .double: pressTwice()
        case .drag, nil: return press(.left)
        }
        sight.arm = nil
    }

    private func slide(_ at: CGPoint, _ by: CGPoint, _ isPad: Bool) {
        if isFresh {
            isFresh = false
            slid = now
            let start = CGPoint(x: at.x - by.x, y: at.y - by.y)
            if sight.arm == .drag {
                sight.arm = nil
                fingers.grab()
                return grab(start, isPad)
            }
            isPanning = !isPad && camera.pans(by)
            // 민 만큼을 재느라 멈춰 있던 첫 걸음은 버린다. 커서가 튀지 않게
            guard !isPad, !isPanning else { return }
            point(camera.spot(at: start))
        }
        if isPad { nudge(by) } else if isPanning { move(by) } else { roll(by) }
    }

    private func grab(_ at: CGPoint, _ isPad: Bool) {
        if !isPad { point(camera.spot(at: at)) }
        held = .left
        slid = now
        sight.hand?.point(spot, held)
    }

    /// 터치패드처럼: 천천히 밀면 자세히, 빨리 밀면 멀리.
    private func nudge(_ by: CGPoint) {
        let gain = 1 + min(1.6, hypot(by.x, by.y) / max(1, (now - slid) * 1000) * 1.1)
        slid = now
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
        isFresh = true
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
        isHolding = false
        for touch in touches {
            if let name = names.removeValue(forKey: ObjectIdentifier(touch)) { act(fingers.up(name, now, isLost: isLost)) }
        }
    }

    // MARK: 미끄러지기

    /// 구르던 것만 조금 더 구른다. 커서와 화면 옮기기는 손을 떼면 멈춘다.
    private func glideOn(_ speed: CGPoint) {
        let (x, y, fast) = (abs(speed.x), abs(speed.y), hypot(speed.x, speed.y))
        guard fast > 260 else { return }
        // 거의 곧게 민 것은 곧게 미끄러진다
        let most = min(1, 4200 / fast)
        self.speed = CGPoint(x: y > x * 2 ? 0 : speed.x * most, y: x > y * 2 ? 0 : speed.y * most)
        stopGlide()
        let link = CADisplayLink(target: Weak(self), selector: #selector(Weak.tick))
        let top = Float(window?.screen.maximumFramesPerSecond ?? 60)
        link.preferredFrameRateRange = CAFrameRateRange(minimum: min(80, top), maximum: top, preferred: top)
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
        roll(by)
        let less = pow(0.04, time)
        speed = CGPoint(x: speed.x * less, y: speed.y * less)
        if hypot(speed.x, speed.y) < 70 { stopGlide() }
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
