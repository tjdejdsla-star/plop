import CoreGraphics
import Foundation

nonisolated extension Far {
    /// 유리에 닿은 손가락들이 무엇을 하려는 것인지 읽는다. 무엇을 누를지는 받는 쪽이 정한다.
    struct Fingers {
        enum Act: Equatable {
            /// 한 손가락으로 톡, 두 손가락으로 톡
            case tap(CGPoint), tapTwo(CGPoint)
            /// 한 손가락으로 민다
            case slide(CGPoint, by: CGPoint)
            /// 길게 눌렀다
            case hold(CGPoint)
            /// 길게 누른 채 움직이기 시작했다, 움직인다, 놓았다
            case grab(CGPoint), drag(CGPoint, by: CGPoint), drop
            /// 길게 눌렀다가 그대로 떼었다
            case letGo(CGPoint)
            /// 두 손가락으로 민다, 벌린다
            case scroll(CGPoint, by: CGPoint), pinch(CGFloat, at: CGPoint, by: CGPoint)
            /// 밀다가 손을 뗀 빠르기(초마다)와 손가락 수. 미끄러지게
            case fling(CGPoint, fingers: Int)
        }

        static let quick: TimeInterval = 0.35
        static let long: TimeInterval = 0.42
        /// 이만큼은 떨린 것으로 본다
        static let slack: CGFloat = 8

        private enum Doing { case nothing, one, held, dragging, two, scrolling, pinching, over }
        private var doing = Doing.nothing
        private var spots: [Int: CGPoint] = [:]
        private var start = CGPoint.zero
        private var began: TimeInterval = 0
        private var hasMoved = false
        private var last = CGPoint.zero
        private var gap: CGFloat = 1
        private var speed = CGPoint.zero
        private var moved: TimeInterval = 0

        var isEmpty: Bool { spots.isEmpty }

        private var center: CGPoint {
            let count = CGFloat(max(spots.count, 1))
            return CGPoint(x: spots.values.reduce(0) { $0 + $1.x } / count, y: spots.values.reduce(0) { $0 + $1.y } / count)
        }
        private var width: CGFloat {
            let two = Array(spots.values.prefix(2))
            return two.count == 2 ? max(1, hypot(two[0].x - two[1].x, two[0].y - two[1].y)) : 1
        }

        mutating func down(_ id: Int, _ point: CGPoint, _ now: TimeInterval) -> [Act] {
            spots[id] = point
            let ends: [Act] = doing == .dragging ? [.drop] : []
            switch spots.count {
            case 1: (doing, hasMoved, began) = (.one, false, now)
            case 2: (doing, hasMoved, began) = (.two, hasMoved || doing == .held || doing == .dragging, now)
            default: doing = .over
            }
            (start, last, gap, speed, moved) = (center, center, width, .zero, now)
            return ends
        }

        /// 길게 누른 때가 되었다.
        mutating func wait() -> [Act] {
            guard doing == .one, !hasMoved else { return [] }
            doing = .held
            return [.hold(last)]
        }

        mutating func move(_ all: [Int: CGPoint], _ now: TimeInterval) -> [Act] {
            for (id, point) in all where spots[id] != nil { spots[id] = point }
            let (here, wide) = (center, width)
            if !hasMoved || doing == .held {
                guard doing == .two || hypot(here.x - start.x, here.y - start.y) > Self.slack else { return [] }
                hasMoved = doing != .two
                if doing == .held {
                    (doing, last) = (.dragging, here)
                    return [.grab(start), .drag(here, by: CGPoint(x: here.x - start.x, y: here.y - start.y))]
                }
            }
            if doing == .two {
                if abs(wide - gap) > 14, abs(wide / gap - 1) > 0.15 {
                    doing = .pinching
                } else if hypot(here.x - start.x, here.y - start.y) > 12 {
                    doing = .scrolling
                } else {
                    return []
                }
                hasMoved = true
            }
            let by = CGPoint(x: here.x - last.x, y: here.y - last.y)
            let time = max(now - moved, 0.001)
            speed = CGPoint(x: speed.x * 0.35 + by.x / time * 0.65, y: speed.y * 0.35 + by.y / time * 0.65)
            (last, moved) = (here, now)
            switch doing {
            case .one: return [.slide(here, by: by)]
            case .dragging: return [.drag(here, by: by)]
            case .scrolling: return [.scroll(here, by: by)]
            case .pinching:
                defer { gap = wide }
                return [.pinch(wide / gap, at: here, by: by)]
            case .nothing, .held, .two, .over: return []
            }
        }

        /// 길게 누르지 않았어도 지금부터 끄는 것으로 본다(끌기 단추를 눌러 두었을 때).
        mutating func grab() { if doing == .one { doing = .dragging } }

        mutating func up(_ id: Int, _ now: TimeInterval, isLost: Bool = false) -> [Act] {
            let here = center
            guard spots.removeValue(forKey: id) != nil else { return [] }
            let was = doing
            doing = spots.isEmpty ? .nothing : .over
            defer { if spots.isEmpty { hasMoved = false } }
            let isFast = now - moved < 0.08 && hypot(speed.x, speed.y) > 120
            switch was {
            case .dragging: return [.drop]
            case _ where isLost: return []
            case .held: return [.letGo(here)]
            case .one where !hasMoved: return now - began < Self.quick ? [.tap(here)] : []
            case .two where !hasMoved: return now - began < Self.quick ? [.tapTwo(here)] : []
            case .one, .scrolling: return isFast ? [.fling(speed, fingers: was == .one ? 1 : 2)] : []
            default: return []
            }
        }
    }
}
