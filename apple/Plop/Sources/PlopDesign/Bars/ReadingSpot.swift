import SwiftUI

/// 긴 대화를 어디까지 읽었는지. 구르는 동안 매 장 바뀌어도 화면을 다시 그리게 하지 않는다.
public final class ReadingSpot {
    /// 맨 위에 걸린 줄과, 다시 열 때 그 줄을 놓을 자리.
    public struct Mark: Sendable {
        public let id: String
        public let anchor: UnitPoint
    }

    var isUp = false
    private var top: (id: String, frame: CGRect)?
    private var page: CGFloat = 0

    public init() {}

    /// 위를 읽고 있으면 그 자리. 맨 아래를 보고 있었으면 nil 이라 다시 열 때도 맨 아래다.
    public var mark: Mark? {
        guard isUp, let top else { return nil }
        // 화면보다 긴 줄은 그 줄의 어디쯤이었는지까지 맞춘다
        let long = top.frame.height - page
        return Mark(id: top.id, anchor: UnitPoint(x: 0.5, y: long > 40 ? min(max(-top.frame.minY / long, 0), 1) : 0))
    }

    func cross(_ id: String, _ frame: CGRect, _ page: CGFloat) { (top, self.page) = ((id, frame), page) }
}

public extension EnvironmentValues {
    @Entry var readingSpot: ReadingSpot?
}

public extension View {
    /// 대화의 줄 하나. 화면의 맨 위에 걸리면 읽던 자리로 적는다.
    func marksSpot(_ id: String) -> some View { modifier(SpotMark(id: id)) }
}

private struct SpotMark: ViewModifier {
    let id: String
    @Environment(\.readingSpot) private var spot

    func body(content: Content) -> some View {
        content.onGeometryChange(for: Crossing?.self) { space in
            let frame = space.frame(in: .scrollView(axis: .vertical))
            guard frame.minY <= 24, frame.maxY > 0 else { return nil }
            // 한 점마다 알리지 않는다
            return Crossing(top: (frame.minY / 8).rounded() * 8, height: frame.height.rounded(), page: (space.bounds(of: .scrollView(axis: .vertical))?.height ?? 0).rounded())
        } action: { now in
            if let now { spot?.cross(id, CGRect(x: 0, y: now.top, width: 0, height: now.height), now.page) }
        }
    }
}

private nonisolated struct Crossing: Equatable {
    let top: CGFloat
    let height: CGFloat
    let page: CGFloat
}
