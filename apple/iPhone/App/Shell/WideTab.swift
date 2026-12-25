import PlopDesign
import PlopScreens
import SwiftUI

/// 넓은 폭의 첫 화면 하나: 왼쪽에 그 화면, 오른쪽에 거기서 연 화면들. 물방울이 있는 홈은 연 것이 없으면 혼자 다 쓴다.
struct WideTab: View {
    let root: Place
    let paths: Paths

    private var stack: [Place] { paths[paths.tab] }

    var body: some View {
        GeometryReader { room in
            HStack(spacing: 0) {
                NavigationStack { PlaceView(root).environment(\.here, stack.first) }
                    .frame(width: isSplit ? min(400, max(300, room.size.width * 0.4)) : nil)
                if isSplit {
                    Rectangle().fill(Tone.edge).frame(width: 1).ignoresSafeArea()
                    main
                }
            }
        }
        .animation(Move.small, value: isSplit)
    }

    private var isSplit: Bool { root != .home || !stack.isEmpty }

    @ViewBuilder private var main: some View {
        if let first = stack.first {
            NavigationStack(path: Binding { Array(stack.dropFirst()) } set: { paths[paths.tab] = [first] + $0 }) {
                PlaceView(first)
                    .environment(\.openDrawer, nil)
                    .environment(\.leave, root == .home ? Leave { paths[paths.tab] = [] } : nil)
                    .navigationDestination(for: Place.self) { place in
                        PlaceView(place).environment(\.openDrawer, nil).environment(\.leave, Leave { paths.back() })
                    }
            }
            .id(first)
        } else if root == .bench {
            BenchAside()
        } else {
            Blank(say("왼쪽에서 골라 주세요"), paths.extra == nil ? paths.tab.icon : .grid).frame(maxHeight: .infinity).background(Tone.page)
        }
    }
}
