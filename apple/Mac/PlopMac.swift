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
            return shot.run { Again(computers) { MacRoot(computers: computers, place: Place(shot.name) ?? .home) } }
        }
        #endif
        PlopMac.main()
    }
}

struct PlopMac: App {
    @State private var computers = Here.computers()

    var body: some Scene {
        Window("plop", id: "main") {
            MacRoot(computers: computers, place: Here.place)
                .frame(minWidth: 720, minHeight: 520)
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1240, height: 820)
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

    static var place: Place {
        #if DEBUG
        Trial.place ?? .home
        #else
        .home
        #endif
    }

    private static let core = URL.applicationSupportDirectory.appending(path: "plop")
}
