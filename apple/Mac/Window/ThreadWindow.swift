import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 스레드 하나만의 창. 화면은 큰 창의 것과 같고, 다른 화면으로 가면 큰 창에서 열린다.
struct ThreadWindow: View {
    static let name = "thread"
    let computers: Computers
    let main: Studio
    @State private var studio: Studio
    @Environment(\.openWindow) private var openWindow

    init(_ thread: Int, computers: Computers, main: Studio) {
        self.computers = computers
        self.main = main
        _studio = State(initialValue: Studio(solo: thread))
    }

    var body: some View {
        if let plop = computers.plop {
            WindowFrame(studio: studio) {
                TitleBar(studio: studio)
                Floor(studio: studio).padding(.bottom, Fit.gap)
            }
            .disabled(studio.over != nil)
            .environment(\.isBehind, studio.over != nil)
            .overlay { if let over = studio.over { OverWindow(studio: studio, over: over).ignoresSafeArea(.container, edges: .top) } }
            .takesDrops(at: studio.scene.main)
            .furnished(by: plop)
            .environment(computers)
            .environment(\.go, Go { go($0) })
            .focusedSceneValue(studio)
            .background { SeatWatch(thread: studio.thread) }
            .navigationTitle(plop.threads.open(studio.thread ?? 0).chat?.title ?? "plop")
        }
    }

    private func go(_ place: Place) {
        if place.isBeside || place.isPen || place.thread == studio.thread {
            studio.go(place)
        } else {
            main.go(place)
            openWindow(id: MacRoot.name)
        }
    }
}
