import PlopDesign
import PlopScreens
import SwiftUI

/// 첫 화면이 옆으로 옮겨 가는 모습. 화면을 미는 쪽(`Pager`)이 적고, 아래 탭과 물방울이 읽는다.
@Observable final class Slide {
    /// 손가락이 화면을 밀고 있으면 어느 탭 쪽으로 얼마나(0…1) 갔는지.
    var pulled: Pulled?
    /// 손을 뗀 순간의 빠르기. 초마다 몇 칸.
    @ObservationIgnored var speed: CGFloat = 0
    /// 화면들이 제자리에 멈춰 있는 탭. 옮겨 가는 동안은 nil.
    var resting: Paths.Tab?
    /// 다른 화면이나 서랍이 첫 화면을 덮고 있다.
    var isCovered = false

    struct Pulled: Equatable {
        let toward: Paths.Tab
        let part: CGFloat
    }

    func isElsewhere(_ tab: Paths.Tab) -> Bool { resting != tab }
    func isAside(_ tab: Paths.Tab) -> Bool { resting != tab || isCovered }
}
