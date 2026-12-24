import PlopDesign
import PlopScreens
import SwiftUI

/// 첫 화면이 옆으로 옮겨 가는 모습. 화면을 미는 쪽(`Pager`)이 적고, 아래 탭과 물방울이 읽는다.
@Observable final class Slide {
    /// 고른 탭. 화면이 아직 밀려오는 중이어도 이미 새 탭이다.
    var chosen: Paths.Tab?
    /// 화면들이 옮겨 가는 중이거나 손가락에 잡혀 있다.
    var isMoving = false { didSet { hold() } }
    /// 글자판이 올라와 있다.
    var isTyping = false { didSet { hold() } }
    /// 손가락이 화면을 밀고 있으면 어느 탭 쪽으로 얼마나(0…1) 갔는지.
    var pulled: Pulled?
    /// 손을 뗀 순간의 빠르기. 초마다 몇 칸.
    @ObservationIgnored var speed: CGFloat = 0
    /// 아직 손을 떼지 않은 아래 탭.
    var pressed: Paths.Tab?
    /// 다른 화면이나 서랍이 첫 화면을 덮고 있다.
    var isCovered = false
    @ObservationIgnored let stands = Dictionary(uniqueKeysWithValues: Paths.Tab.allCases.map { ($0, BarStand()) })

    struct Pulled: Equatable {
        let toward: Paths.Tab
        let part: CGFloat
    }

    func isElsewhere(_ tab: Paths.Tab) -> Bool { chosen != tab }
    func isAside(_ tab: Paths.Tab) -> Bool { chosen != tab || isCovered }
    /// 다른 탭을 누르고 있다. 손을 떼면 떠난다.
    func isParting(_ tab: Paths.Tab) -> Bool { chosen == tab && pressed.map { $0 != tab } == true }

    /// 글자판 위에 올라앉은 아래 칸은 화면에 두고, 나머지 때는 제자리에 남긴다.
    var holdsBar: Bool { isMoving && !isTyping }

    private func hold() {
        for stand in stands.values where stand.isHeld != holdsBar { stand.isHeld = holdsBar }
    }
}

/// 화면들이 옮겨 가는 동안 제자리에 남은 아래 칸. 탭을 고르는 순간 그 탭의 것으로 바뀐다.
struct StillBar: View {
    let slide: Slide
    /// 아래 탭이 안전한 자리 위로 차지하는 높이.
    let room: CGFloat
    /// 첫 화면의 쓰는 칸을 눌렀다.
    let write: () -> Void

    var body: some View {
        if slide.holdsBar, let tab = slide.chosen, let stand = slide.stands[tab], let face = stand.face {
            Color.clear
                .allowsHitTesting(false)
                .bottomBar(on: stand.ground) {
                    face.allowsHitTesting(false).overlay {
                        Color.clear.contentShape(Rectangle()).onTapGesture { if tab == .home { write() } else { stand.isAsked = true } }
                    }
                }
                .safeAreaPadding(.bottom, room)
                .accessibilityHidden(true)
        }
    }
}
