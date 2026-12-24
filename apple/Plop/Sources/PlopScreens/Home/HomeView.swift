import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 첫 화면: 큰 물방울, 하는 중인 일과 내 차례, 쓰는 칸. Mac 에서는 오른쪽에 내 차례와 지난 대화가 함께 선다.
///
/// 앱의 틀이 서랍이나 탭으로 이 화면을 옆으로 밀 때는 `.environment(\.isAside, true)` 로 알린다.
public struct HomeView: View {
    @Environment(Plop.self) private var plop
    @Environment(\.homeWater) private var kept
    @State private var own = WaterDirector()

    public init() {}

    public var body: some View {
        #if os(macOS)
        HomeDesk(plop: plop, water: kept ?? own)
        #else
        HomeStage(plop: plop, water: kept ?? own).background(Tone.page)
        #endif
    }
}

#Preview { HomeView().furnished(by: .sample) }
