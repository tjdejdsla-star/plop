import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 아이폰의 틀: 아래 탭 넷과 오른쪽에서 밀려 들어오는 화면.
struct PhoneRoot: View {
    let computers: Computers
    @State private var paths = Paths(Paired.place)
    @Environment(\.scenePhase) private var phase

    var body: some View {
        if let plop = computers.plop {
            tabs
                .words(of: plop)
                .groundwork()
                .shotLook()
                .environment(plop)
                .environment(computers)
                .environment(\.go, Go { paths.go($0) })
                .onChange(of: phase, initial: true) { _, phase in
                    if phase == .active { computers.appear() } else if phase == .background { Task { await computers.vanish() } }
                }
        } else {
            NavigationStack { PairView() }.groundwork()
        }
    }

    private var tabs: some View {
        TabView(selection: $paths.tab) {
            Tab("plop", systemImage: "drop", value: .home) { stack(.home, HomeView()) }
            Tab(say("메모"), systemImage: "note.text", value: .memos) { stack(.memos, MemosView()) }
            Tab(say("작업실"), systemImage: "square.split.2x1", value: .bench) { stack(.bench, BenchView()) }
            Tab(say("프로젝트"), systemImage: "folder", value: .projects) { stack(.projects, ProjectsView()) }
        }
    }

    private func stack(_ tab: Paths.Tab, _ root: some View) -> some View {
        NavigationStack(path: $paths[tab]) {
            root.navigationDestination(for: Place.self) { place in
                PlaceView(place)
                    .toolbarVisibility(.hidden, for: .tabBar)
                    .environment(\.leave, Leave { paths.back() })
            }
        }
    }
}
