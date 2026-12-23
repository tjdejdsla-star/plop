import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

@main enum Start {
    static func main() {
        #if DEBUG
        // 사진 찍기로 켜졌으면 그 화면만 보이지 않는 자리에 띄운다(tools/shot.sh)
        if let shot = Shot.current {
            let computers = Trial.computers()
            return shot.run {
                Again(computers) {
                    let studio = Studio(Place(shot.name) ?? .home)
                    MacRoot(computers: computers, studio: studio).onAppear { Menus.stand(for: studio, computers) }
                }
            }
        }
        #endif
        PlopMac.main()
    }
}

struct PlopMac: App {
    @NSApplicationDelegateAdaptor private var tend: Tend
    @State private var computers = Here.computers()
    @State private var studio = Here.studio()

    var body: some Scene {
        Window("plop", id: MacRoot.name) {
            MacRoot(computers: computers, studio: studio)
                .frame(minWidth: 720, minHeight: 520)
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1240, height: 820)
        .commands { Menus(main: studio, computers: computers) }

        WindowGroup("plop", id: ThreadWindow.name, for: Int.self) { $thread in
            if let thread {
                ThreadWindow(thread, computers: computers, main: studio)
                    .frame(minWidth: 460, minHeight: 420)
            }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 720, height: 780)
        .commandsRemoved()
    }
}

/// 이 Mac 의 본체를 찾아 잇는다.
enum Here {
    static func computers() -> Computers {
        #if DEBUG
        Trial.computers()
        #else
        Computers(here: Host.current().localizedName ?? "Mac", folder: core, keeping: core.appending(path: "app"))
        #endif
    }

    /// 보던 자리. 시험하느라 화면을 정해 켰으면 남기지 않는다.
    static func studio() -> Studio {
        #if DEBUG
        if let place = Trial.place { return Studio(place) }
        #endif
        return Studio(kept: .standard)
    }

    private static let core = URL.applicationSupportDirectory.appending(path: "plop")
}
