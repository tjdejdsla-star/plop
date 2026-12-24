import PlopScreens
import PlopStore
import SwiftUI

/// 메뉴 막대. 앞에 있는 창에 대해서 하고, 앞에 있는 것이 없으면 큰 창에 대해서 한다.
struct Menus: Commands {
    let main: Studio
    let computers: Computers
    let doors: Doors
    @FocusedValue(Studio.self) private var front
    @Environment(\.openWindow) private var open

    var body: some Commands {
        let studio = front ?? main
        let _ = doors.meet(front: front) { open(id: MacRoot.name) }
        let hands = Hands(studio, computers.plop) { open(id: ThreadWindow.name, value: $0) }
        CommandGroup(replacing: .appSettings) { DeedButton(deed: .settings, hands: hands, show: show) }
        CommandGroup(replacing: .newItem) { DeedButtons(group: .file, hands: hands, show: show) }
        CommandGroup(replacing: .saveItem) {}
        CommandGroup(replacing: .sidebar) { DeedButtons(group: .look, hands: hands, show: show) }
        CommandMenu(DeedGroup.thread.title) {
            DeedButtons(group: .thread, hands: hands, show: show)
            if !studio.isSolo { TabButtons(studio: studio, faces: hands.shown) }
        }
        CommandGroup(replacing: .help) {
            DeedButton(deed: .help, hands: Hands(main, computers.plop), show: show)
            DeedButton(deed: .keys, hands: Hands(main, computers.plop), show: show)
        }
    }

    /// 창이 닫혀 있을 때 메뉴에서 고르면 먼저 창을 연다.
    private func show() { if front == nil { open(id: MacRoot.name) } }
}

private struct DeedButtons: View {
    let group: DeedGroup
    let hands: Hands
    let show: () -> Void

    var body: some View {
        let rows = group.rows
        ForEach(rows.indices, id: \.self) { i in
            if i > 0 { Divider() }
            ForEach(rows[i], id: \.self) { DeedButton(deed: $0, hands: hands, show: show) }
        }
    }
}

private struct DeedButton: View {
    let deed: Deed
    let hands: Hands
    let show: () -> Void

    var body: some View {
        Button(hands.words(deed)) {
            if deed != .closeWindow, deed != .closeTab { show() }
            hands(deed)
        }
        .keyboardShortcut(deed.stroke?.shortcut)
        .disabled(!hands.can(deed))
    }
}

/// 열어 둔 탭들. ⌥⌘9 는 몇 개를 열어 두었든 마지막 탭이다.
private struct TabButtons: View {
    let studio: Studio
    let faces: [TabFace]

    var body: some View {
        if !faces.isEmpty { Divider() }
        ForEach(faces.indices, id: \.self) { i in
            Button(faces[i].title) { studio.go(.thread(faces[i].id)) }
                .keyboardShortcut(key(i).map { KeyboardShortcut($0, modifiers: [.option, .command]) })
        }
    }

    private func key(_ i: Int) -> KeyEquivalent? {
        if i < 8 { KeyEquivalent(Character("\(i + 1)")) } else if i == faces.count - 1 { "9" } else { nil }
    }
}

#if DEBUG
extension Menus {
    /// 보이지 않는 자리에 켠 앱에는 메뉴 막대가 없다. 글쇠를 눌러 볼 수 있게 같은 줄로 세운다.
    static func stand(for studio: Studio, _ computers: Computers) {
        let hands = Hands(studio, computers.plop)
        let bar = NSMenu()
        for group in DeedGroup.allCases {
            bar.addItem(withTitle: group.title, action: nil, keyEquivalent: "").submenu = NSHostingMenu(rootView: DeedButtons(group: group, hands: hands) {})
        }
        bar.addItem(withTitle: "plop", action: nil, keyEquivalent: "").submenu = NSHostingMenu(rootView: Group {
            DeedButton(deed: .settings, hands: hands) {}
            DeedButton(deed: .help, hands: hands) {}
            DeedButton(deed: .keys, hands: hands) {}
        })
        NSApp.mainMenu = bar
    }
}
#endif
