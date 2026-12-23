#if os(iOS)
import ActivityKit
import Foundation

/// 실시간 현황 하나의 이름표.
public nonisolated struct Doing: ActivityAttributes {
    public typealias ContentState = DoingState
    public var computer: String

    public init(computer: String) { self.computer = computer }

    /// 이만큼 새 소식이 없으면 묵은 것으로 보인다.
    public static let stale: TimeInterval = 30 * 60

    /// 떠 있는 현황을 지금 모습으로 고친다. 보일 것이 없으면 거둔다.
    static func fix(to glance: Glance) async {
        for activity in Activity<Doing>.activities {
            if let state = DoingState(glance) {
                await activity.update(ActivityContent(state: state, staleDate: .now + stale))
            } else {
                await activity.end(ActivityContent(state: .over(glance, after: activity.content.state), staleDate: nil), dismissalPolicy: .after(.now + 20))
            }
        }
    }
}
#endif
