import PlopScreens
import SwiftUI

/// 서랍을 여닫는 손짓. 닫혀 있으면 왼쪽에서 오른쪽으로 밀 때, 열려 있으면 어디서든 옆으로 밀 때.
struct DrawerPan: UIGestureRecognizerRepresentable {
    let drawer: Drawer

    /// 여는 손짓이 시작되는 왼쪽 자리. 화면 너비에 대한 비율이다. 그 오른쪽에서는 탭이 넘어간다.
    static let side: CGFloat = 0.36

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Judge { Judge(drawer) }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.maximumNumberOfTouches = 1
        pan.delegate = context.coordinator
        return pan
    }

    func handleUIGestureRecognizerAction(_ pan: UIPanGestureRecognizer, context: Context) {
        guard let view = pan.view else { return }
        // 화면의 41% 를 끌면 다 열린다
        let span = max(1, min(420, view.bounds.width) * 0.41)
        switch pan.state {
        case .began: drawer.grab()
        case .changed: drawer.pull(pan.translation(in: view).x / span, span: span)
        case .ended: drawer.drop(pace: pan.velocity(in: view).x, span: span)
        case .cancelled, .failed: drawer.drop(pace: 0, span: span)
        default: break
        }
    }

    final class Judge: NSObject, UIGestureRecognizerDelegate {
        private let drawer: Drawer
        /// 쓰는 칸과 아래 탭에서 시작한 손짓은 받지 않는다.
        private static let floor: CGFloat = 165

        init(_ drawer: Drawer) { self.drawer = drawer }

        func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
            guard let pan = gesture as? UIPanGestureRecognizer, let view = pan.view else { return false }
            let speed = pan.velocity(in: view), now = pan.location(in: view), moved = pan.translation(in: view)
            let start = CGPoint(x: now.x - moved.x, y: now.y - moved.y)
            if drawer.isOpen { return abs(speed.x) > abs(speed.y) * 1.2 && !view.holdsSide(at: start, rightward: speed.x > 0) }
            guard speed.x > 0, isNear(start, in: view), speed.x > abs(speed.y) * (start.x < 36 ? 0.75 : 1.2) else { return false }
            return !view.holdsSide(at: start, rightward: true)
        }

        /// 여는 손짓인지 먼저 가린 뒤에 목록이 구른다. 비스듬히 밀 때 목록이 손가락을 채 가지 않는다.
        func gestureRecognizer(_ gesture: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool {
            guard other is UIPanGestureRecognizer, other.view is UIScrollView, let view = gesture.view else { return false }
            return drawer.isOpen || isNear(gesture.location(in: view), in: view)
        }

        private func isNear(_ start: CGPoint, in view: UIView) -> Bool {
            start.x < view.bounds.width * DrawerPan.side && start.y < view.bounds.height - Self.floor
        }
    }
}

extension UIView {
    /// 손가락 밑에 스스로 옆으로 움직이는 것이 있는지: 옆으로 구르는 목록, 물방울.
    func holdsSide(at point: CGPoint, rightward: Bool) -> Bool {
        var under = hitTest(point, with: nil)
        while let one = under, one !== self {
            if let roll = one as? UIScrollView, roll.contentSize.width > roll.bounds.width + 1 {
                let isAtEnd = rightward ? roll.contentOffset.x <= 0 : roll.contentOffset.x >= roll.contentSize.width - roll.bounds.width
                if !isAtEnd { return true }
            }
            under = one.superview
        }
        return hasWall(at: point, from: self)
    }

    private func hasWall(at point: CGPoint, from root: UIView) -> Bool {
        guard !isHidden else { return false }
        if self is SwipeWall.Wall, bounds.contains(convert(point, from: root)) { return true }
        return subviews.contains { $0.hasWall(at: point, from: root) }
    }
}
