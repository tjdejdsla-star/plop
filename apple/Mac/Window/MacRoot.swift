import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 큰 창: 제목 막대, 왼쪽 메뉴, 바닥, 상태 줄. 설정과 찾기는 그 위에 뜬다.
struct MacRoot: View {
    static let name = "main"
    let computers: Computers
    @State private var studio: Studio
    @Environment(\.openWindow) private var openWindow
    @Environment(\.accessibilityReduceMotion) private var isCalm

    init(computers: Computers, studio: Studio) {
        self.computers = computers
        _studio = State(initialValue: studio)
    }

    var body: some View {
        if let plop = computers.plop {
            let apart = Go { if let id = $0.thread { openWindow(id: ThreadWindow.name, value: id) } }
            WindowFrame(studio: studio) {
                VStack(spacing: 0) {
                    TitleBar(studio: studio)
                    HStack(spacing: 0) {
                        Rail(studio: studio)
                        Floor(studio: studio)
                    }
                    StatusLine(studio: studio)
                }
                .disabled(studio.over != nil)
                .environment(\.isBehind, studio.over != nil)
                .accessibilityHidden(studio.over != nil)
            }
            // 어두운 막이 제목 막대까지 덮는다
            .overlay { if let over = studio.over { OverWindow(studio: studio, over: over).ignoresSafeArea(.container, edges: .top).transition(.opacity) } }
            .animation(isCalm ? nil : .easeOut(duration: 0.18), value: studio.over == nil)
            .overlay { FirstGate().ignoresSafeArea(.container, edges: .top) }
            .takesDrops(at: studio.scene.main)
            .environment(\.apart, apart)
            .environment(\.threadWays, ThreadWays { TabMenu(id: $0, isPinned: false, studio: studio, plop: plop, room: studio.project(plop), apart: apart, near: []).ways })
            .tellsHappenings()
            .tellsNews()
            .furnished(by: plop)
            .environment(computers)
            .environment(\.shortcuts, Shortcuts.all)
            .environment(\.go, Go { studio.go($0) })
            .focusedSceneValue(studio)
            .onOpenURL { if let knock = Knock($0) { studio.take(knock, plop) } }
            .background { SeatWatch(thread: nil) }
            .onChange(of: plop.threads.bench.value == nil, initial: true) { returnWindows(plop) }
            .onAppear { computers.appear() }
        } else {
            PairView().groundwork().environment(computers)
        }
    }

    /// 지난번에 따로 띄워 둔 스레드 창을 다시 띄운다. 로그인할 때 저절로 켜져 큰 창을 띄우지 않았으면 이것도 띄우지 않는다.
    private func returnWindows(_ plop: Plop) {
        guard let rows = plop.threads.bench.value else { return }
        Task {
            try? await Task.sleep(for: .milliseconds(200))
            guard WindowSeats.main?.isVisible == true else { return }
            for id in WindowSeats.shared.takeBack(among: Set(rows.map(\.id))) { openWindow(id: ThreadWindow.name, value: id) }
        }
    }
}

/// 창 하나의 바탕. 너비를 재서 무엇을 나란히 놓을지 정하게 하고, 창 전체의 글쇠를 듣는다.
struct WindowFrame<Content: View>: View {
    private let studio: Studio
    private let content: Content

    init(studio: Studio, @ViewBuilder content: () -> Content) {
        self.studio = studio
        self.content = content()
    }

    var body: some View {
        content
            // 안의 것이 넘쳐도 창의 너비를 잰다
            .frame(minWidth: 0, maxWidth: .infinity)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { studio.height = $0 }
            .background(Tone.desk)
            .background { WindowKeys(studio: studio) }
            .ignoresSafeArea(.container, edges: .top)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { if studio.width != $0 { studio.width = $0 } }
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
            Button("") { hands.retreat() }.keyboardShortcut(.escape, modifiers: []).disabled(!hands.canRetreat || isWriting || studio.over != nil)
            // ⌘+ 를 ⇧ 없이 눌러도
            Button("") { hands(.larger) }.keyboardShortcut("=")
            Button("") { hands(.aside) }.keyboardShortcut("\\")
        }
        .opacity(0)
        .accessibilityHidden(true)
    }

    private var isWriting: Bool { plop.pens[studio.thread.map { .thread($0) } ?? .home].isTyping }
}
