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
            if let posed = Posed(shot.name, computers) { return shot.run { Again(computers) { posed } } }
            return shot.run(framed: true) {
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

    var body: some Scene {
        let (computers, studio) = (tend.computers, tend.studio)
        Window("plop", id: MacRoot.name) {
            MacRoot(computers: computers, studio: studio)
                .environment(tend.outside?.keeper)
                .environment(tend.outside?.updater)
                .environment(\.macHand, MacHand(restart: tend.outside.map { outside in { await outside.keeper.restart() } }, switches: tend.outside == nil ? [] : [LoginItem.knob]))
                .frame(minWidth: 700, minHeight: 560)
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1440, height: 900)
        .commands { Menus(main: studio, computers: computers, doors: tend.doors) }

        WindowGroup("plop", id: ThreadWindow.name, for: Int.self) { $thread in
            if let thread {
                ThreadWindow(thread, computers: computers, main: studio)
                    .frame(minWidth: 460, minHeight: 420)
            }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 690, height: 740)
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

    /// 본체를 켜고 메뉴 막대, 노치, 알림을 세우는 것. 시험판은 사람의 화면과 로그인 항목을 건드리지 않는다.
    static func outside(_ computers: Computers, _ doors: Doors, menu: @escaping () -> NSMenu) -> Outside? {
        #if DEBUG
        nil
        #else
        Outside(computers: computers, doors: doors, menu: menu, folder: core)
        #endif
    }

    private static let core = URL.applicationSupportDirectory.appending(path: "plop")
}
