import PlopDesign
import PlopScreens
import SwiftUI

/// 넓은 폭의 탭 하나: 왼쪽에 그 탭의 첫 화면, 오른쪽에 거기서 연 화면들. 물방울이 있는 홈은 연 것이 없으면 혼자 다 쓴다.
struct WideTab: View {
    let tab: Paths.Tab
    let paths: Paths
    let noted: (PlaceView) -> AnyView

    private var stack: [Place] { paths[tab] }

    var body: some View {
        GeometryReader { room in
            HStack(spacing: 0) {
                NavigationStack { noted(PlaceView(tab.place)).environment(\.here, stack.first) }
                    .frame(width: isSplit ? min(400, max(300, room.size.width * 0.4)) : nil)
                if isSplit {
                    Rectangle().fill(Tone.line).frame(width: 0.5).ignoresSafeArea()
                    main
                }
            }
        }
        .animation(Move.small, value: isSplit)
    }

    private var isSplit: Bool { tab != .home || !stack.isEmpty }

    @ViewBuilder private var main: some View {
        if let first = stack.first {
            NavigationStack(path: Binding { Array(stack.dropFirst()) } set: { paths[tab] = [first] + $0 }) {
                noted(PlaceView(first))
                    .toolbar {
                        if tab == .home {
                            ToolbarItem(placement: .topBarLeading) { BarButton(.close, say("닫기")) { paths[tab] = [] } }
                        }
                    }
                    .navigationDestination(for: Place.self) { place in
                        noted(PlaceView(place)).environment(\.leave, Leave { paths.back() })
                    }
            }
            .id(first)
        } else {
            Blank(say("왼쪽에서 골라 주세요"), tab.icon).frame(maxHeight: .infinity).background(Tone.page)
        }
    }
}
