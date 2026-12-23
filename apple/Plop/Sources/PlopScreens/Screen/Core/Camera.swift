import CoreGraphics
import Foundation
import PlopData

nonisolated extension Far {
    /// 폰의 유리에 Mac 화면의 어디를 얼마나 크게 보이나. 자리는 화면 공유의 점으로 잰다.
    struct Camera: Equatable {
        /// 유리의 크기와, 단추에 가려지지 않는 자리
        private(set) var glass = CGRect.zero
        /// Mac 화면 모두의 크기
        private(set) var world = CGSize.zero
        /// 지금 고른 모니터. 고르지 않았으면 모두
        private(set) var part = CGRect.zero
        private(set) var scale: CGFloat = 1
        /// Mac 화면의 왼쪽 위가 유리의 어디에 있나
        private(set) var origin = CGPoint.zero

        static let most: CGFloat = 3

        /// 고른 것이 다 들어오는 크기
        var least: CGFloat { part.isEmpty || glass.isEmpty ? 1 : min(glass.width / part.width, glass.height / part.height) }
        var isWide: Bool { scale > least * 1.01 }

        /// 유리의 크기가 바뀌었다(돌렸거나 글자판이 올라왔다). 다 보고 있었으면 다시 다 보이게, 아니면 보던 가운데를 지킨다.
        mutating func fit(_ glass: CGRect) {
            guard glass != self.glass else { return }
            let (wasWide, middle) = (isWide && !self.glass.isEmpty, spot(at: CGPoint(x: self.glass.midX, y: self.glass.midY)))
            self.glass = glass
            if wasWide { center(on: middle, max(scale, least)) } else { show(part) }
        }

        mutating func use(_ world: CGSize) {
            self.world = world
            show(CGRect(origin: .zero, size: world))
        }

        /// 그만큼이 다 보이게.
        mutating func show(_ part: CGRect) {
            self.part = part
            center(on: CGPoint(x: part.midX, y: part.midY), least)
        }

        var isReady: Bool { !glass.isEmpty && world != .zero }

        /// 그 자리가 유리에 꽉 차게. 다시 줄이면 전체가 보인다.
        mutating func look(at place: CGRect) {
            guard !place.isEmpty, !glass.isEmpty else { return }
            center(on: CGPoint(x: place.midX, y: place.midY), min(max(min(glass.width / place.width, glass.height / place.height), least), max(Self.most, least)))
        }

        private mutating func center(on spot: CGPoint, _ scale: CGFloat) {
            self.scale = scale
            origin = CGPoint(x: glass.midX - spot.x * scale, y: glass.midY - spot.y * scale)
            settle()
        }

        func spot(at point: CGPoint) -> CGPoint { CGPoint(x: (point.x - origin.x) / scale, y: (point.y - origin.y) / scale) }
        func point(of spot: CGPoint) -> CGPoint { CGPoint(x: origin.x + spot.x * scale, y: origin.y + spot.y * scale) }

        /// 손가락 아래의 것이 그대로 손가락 아래에 있게 키우고 줄인다.
        mutating func zoom(_ by: CGFloat, at point: CGPoint) {
            let under = spot(at: point)
            scale = min(max(scale * by, least), max(Self.most, least))
            origin = CGPoint(x: point.x - under.x * scale, y: point.y - under.y * scale)
            settle()
        }

        mutating func pan(_ by: CGPoint) {
            origin = CGPoint(x: origin.x + by.x, y: origin.y + by.y)
            settle()
        }

        /// 커서가 가장자리에 닿으면 따라간다.
        mutating func follow(_ spot: CGPoint) {
            guard isWide else { return }
            let (at, safe) = (point(of: spot), glass.insetBy(dx: glass.width * 0.18, dy: glass.height * 0.18))
            pan(CGPoint(x: min(max(at.x, safe.minX), safe.maxX) - at.x, y: min(max(at.y, safe.minY), safe.maxY) - at.y))
        }

        /// 보고 있는 것 밖의 빈 곳이 들어오지 않게. 유리보다 작으면 가운데에 둔다.
        private mutating func settle() {
            func hold(_ value: CGFloat, _ low: CGFloat, _ size: CGFloat, _ from: CGFloat, _ room: CGFloat) -> CGFloat {
                let (near, wide) = (low * scale, size * scale)
                if wide <= room { return from + (room - wide) / 2 - near }
                return min(max(value, from + room - wide - near), from - near)
            }
            origin = CGPoint(
                x: hold(origin.x, part.minX, part.width, glass.minX, glass.width), y: hold(origin.y, part.minY, part.height, glass.minY, glass.height))
        }

        /// 모니터가 여럿이면 저마다의 자리. Mac 이 알려 준 자리를 화면 공유의 점으로 옮긴다.
        static func parts(_ displays: [ScreenState.Display], in world: CGSize) -> [CGRect] {
            guard displays.count > 1, world.width > 0 else { return [] }
            let all = displays.map { CGRect(x: $0.x, y: $0.y, width: $0.width, height: $0.height) }
            let whole = all.dropFirst().reduce(all[0]) { $0.union($1) }
            let (x, y) = (world.width / whole.width, world.height / whole.height)
            // 가로와 세로가 다르게 늘어났으면 그사이 모니터가 바뀐 것이다
            guard abs(x - y) < max(x, y) * 0.02 else { return [] }
            return all.map { CGRect(x: ($0.minX - whole.minX) * x, y: ($0.minY - whole.minY) * y, width: $0.width * x, height: $0.height * y) }
                .sorted { ($0.minX, $0.minY) < ($1.minX, $1.minY) }
        }
    }
}
