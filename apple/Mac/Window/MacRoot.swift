import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 큰 창: 제목 막대, 왼쪽 메뉴, 바닥, 상태 줄.
struct MacRoot: View {
    static let name = "main"
    let computers: Computers
    @State private var studio: Studio
    @Environment(\.openWindow) private var openWindow

    init(computers: Computers, studio: Studio) {
        self.computers = computers
        _studio = State(initialValue: studio)
    }

    var body: some View {
        if let plop = computers.plop {
            WindowFrame(studio: studio) { hasLights in
                TitleBar(studio: studio, hasLights: hasLights)
                HStack(spacing: 0) {
                    Rail(studio: studio, turns: plop.work.count)
                    Floor(studio: studio)
                }
                StatusLine(studio: studio)
            }
            .overlay { if studio.isFinding { Finder(studio: studio) } }
            .animation(.easeOut(duration: 0.08), value: studio.isFinding)
            .overlay { FirstGate() }
            .takesDrops(at: studio.scene.main)
            .environment(\.apart, Go { if let id = $0.thread { openWindow(id: ThreadWindow.name, value: id) } })
            .furnished(by: plop)
            .environment(computers)
            .environment(\.shortcuts, Shortcuts.all)
            .environment(\.go, Go { studio.go($0) })
            .focusedSceneValue(studio)
            .onOpenURL { if let knock = Knock($0) { studio.take(knock, plop) } }
            .onAppear { computers.appear() }
        } else {
            PairView().groundwork().environment(computers)
        }
    }
}

/// 창 하나의 바탕. 너비를 재서 무엇을 나란히 놓을지 정하게 하고, 창 전체의 글쇠를 듣는다.
struct WindowFrame<Content: View>: View {
    private let studio: Studio
    private let content: (Bool) -> Content
    @State private var hasLights = true

    init(studio: Studio, @ViewBuilder content: @escaping (_ hasLights: Bool) -> Content) {
        self.studio = studio
        self.content = content
    }

    var body: some View {
        VStack(spacing: 0) { content(hasLights) }
            .background(Tone.desk)
            .background { WindowKeys(studio: studio) }
            .ignoresSafeArea(.container, edges: .top)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { if studio.width != $0 { studio.width = $0 } }
            .background { WindowTend(hasLights: $hasLights) }
    }
}

/// 메뉴에 적지 않는 글쇠.
private struct WindowKeys: View {
    let studio: Studio
    @Environment(Plop.self) private var plop

    var body: some View {
        let hands = Hands(studio, plop)
        Group {
            // 글을 쓰는 중의 esc 는 쓰는 칸이 받는다
            Button("") { hands.stop() }.keyboardShortcut(.escape, modifiers: []).disabled(!hands.canStop || isWriting || studio.isFinding)
            // ⌘+ 를 ⇧ 없이 눌러도
            Button("") { hands(.larger) }.keyboardShortcut("=")
        }
        .opacity(0)
        .accessibilityHidden(true)
    }

    private var isWriting: Bool { plop.pens[studio.thread.map { .thread($0) } ?? .home].isTyping }
}
