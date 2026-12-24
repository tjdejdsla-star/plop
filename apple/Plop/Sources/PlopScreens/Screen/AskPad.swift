#if os(iOS)
import PlopData
import PlopDesign
import QuartzCore
import SwiftUI
import UIKit

/// Mac 에 뜬 창만 잘라 보이는 유리. 톡 친 자리가 그대로 그 창의 그 자리를 누른다.
struct AskGlass: UIViewRepresentable {
    let sight: Far.Sight
    let place: CGRect

    func makeUIView(context: Context) -> AskPad { AskPad(sight, place) }
    func updateUIView(_ pad: AskPad, context: Context) { pad.place = place }
}

final class AskPad: UIView, Far.Pane {
    /// Mac 화면 모두에서 차지하는 자리(0~1)
    var place: CGRect { didSet { if place != oldValue { setNeedsLayout() } } }
    private let sight: Far.Sight
    private let input: TermInput
    private let world = FarWorld()
    private let edge = CALayer()
    private let thud = UIImpactFeedbackGenerator(style: .light)
    private var size = CGSize.zero

    init(_ sight: Far.Sight, _ place: CGRect) {
        (self.sight, self.place) = (sight, place)
        input = TermInput(sight)
        super.init(frame: .zero)
        clipsToBounds = true
        edge.backgroundColor = UIColor.black.cgColor
        edge.cornerCurve = .continuous
        world.layer.actions = ["position": NSNull(), "transform": NSNull()]
        layer.addSublayer(world.layer)
        layer.mask = edge
        addSubview(input)
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tap)))
        isAccessibilityElement = true
        accessibilityLabel = say("Mac 허용 창")
        accessibilityTraits = .allowsDirectInteraction
        sight.glass = self
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    /// 화면 공유의 점으로 잰 창의 자리.
    private var part: CGRect { CGRect(x: place.minX * size.width, y: place.minY * size.height, width: place.width * size.width, height: place.height * size.height) }
    private var scale: CGFloat { part.isEmpty ? 1 : bounds.width / part.width }

    override func layoutSubviews() {
        super.layoutSubviews()
        let (part, scale) = (part, scale)
        FarWorld.still {
            world.place(at: CGPoint(x: -part.minX * scale, y: -part.minY * scale), scale)
            // 창 밖이 비치지 않게 조금 안쪽을 창처럼 둥글게 자른다
            edge.frame = bounds.insetBy(dx: 4 * scale, dy: 4 * scale)
            edge.cornerRadius = 24 * scale
        }
    }

    // MARK: 그림

    func use(_ size: CGSize, _ parts: [CGRect], _ tiles: [Far.Tile]) {
        self.size = size
        world.use(size, tiles)
        setNeedsLayout()
    }

    func draw(_ tiles: [Far.Tile]) { world.draw(tiles) }
    func cursor(_ cursor: Far.Cursor?) {}
    func look(at place: CGRect) {}
    func setTyping(_ isOn: Bool) { _ = isOn ? input.becomeFirstResponder() : input.resignFirstResponder() }

    // MARK: 누르기

    @objc private func tap(_ touch: UITapGestureRecognizer) {
        guard let hand = sight.hand, !part.isEmpty else { return }
        let (at, part, scale) = (touch.location(in: self), part, scale)
        let spot = CGPoint(x: part.minX + at.x / scale, y: part.minY + at.y / scale)
        thud.impactOccurred()
        Task {
            // 커서가 먼저 닿아야 눌리는 단추가 있고, 곧바로 떼면 알아채지 못하는 앱이 있다
            hand.point(spot)
            try? await Task.sleep(for: .seconds(0.03))
            hand.point(spot, .left)
            try? await Task.sleep(for: .seconds(0.05))
            hand.point(spot)
        }
    }
}
#endif
