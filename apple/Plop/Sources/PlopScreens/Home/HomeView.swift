import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 첫 화면: 큰 물방울, 하는 중인 일과 내 차례, 쓰는 칸. 넓은 창에서는 오른쪽에 내 차례와 대화 기록이 함께 선다.
///
/// 앱의 틀이 서랍이나 탭으로 이 화면을 옆으로 밀 때는 `.environment(\.isAside, true)` 로 알린다.
public struct HomeView: View {
    @Environment(Plop.self) private var plop
    @Environment(\.homeWater) private var kept
    @State private var own = WaterDirector()

    public init() {}

    public var body: some View {
        GeometryReader { space in
            let water = kept ?? own
            let hasSide = space.size.width >= 820 && space.size.height >= 480
            HStack(spacing: 0) {
                HomeStage(plop: plop, water: water, hasSide: hasSide)
                if hasSide { HomeSide(plop: plop).frame(width: space.size.width >= 1000 ? 344 : 300) }
            }
        }
        .background(Tone.page)
    }
}

#Preview { HomeView().furnished(by: .sample) }
