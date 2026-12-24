import AppIntents
import AppKit
import PlopScreens
import PlopStore

/// 앱 전체를 돌본다. 이어진 컴퓨터와 큰 창, 창 밖의 것들을 앱이 켜져 있는 동안 들고 있는다.
/// 창을 모두 닫아도 plop 은 메뉴 막대에 남아 일한다.
final class Tend: NSObject, NSApplicationDelegate {
    let computers = Here.computers()
    let studio = Here.studio()
    private(set) lazy var doors = Doors(main: studio, computers: computers)
    /// 시험판에는 없다.
    private(set) lazy var outside = Here.outside(computers, doors) { [weak self] in self?.menu() ?? NSMenu() }
    private var ear: Any?
    private var icon: DockIcon?

    func applicationWillFinishLaunching(_ note: Notification) {
        AppDependencyManager.shared.add(dependency: self)
    }

    func applicationDidFinishLaunching(_ note: Notification) {
        // SwiftUI 는 메뉴를 열어 볼 때만 줄의 흐림을 고친다. 그 사이에 할 수 있게 된 일도 글쇠가 먹도록, 글쇠가 오면 먼저 고친다
        ear = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            if !event.modifierFlags.isDisjoint(with: [.command, .control, .option]) { NSApp.mainMenu?.freshen() }
            return event
        }
        icon = DockIcon()
        guard let outside else { return }
        outside.start()
        NSApp.servicesProvider = self
        NotificationCenter.default.addObserver(self, selector: #selector(habitsChanged), name: UserDefaults.didChangeNotification, object: nil)
        // 로그인할 때 저절로 켜졌으면 창을 띄우지 않는다. 부른 적이 없는 창이 바탕을 가린다
        if NSAppleEventManager.shared().currentAppleEvent?.isAtLogin == true { NSApp.windows.first { $0.identifier?.rawValue.hasPrefix(MacRoot.name) == true }?.close() }
    }

    func applicationDidBecomeActive(_ note: Notification) { outside?.turn(front: true) }
    func applicationDidResignActive(_ note: Notification) { outside?.turn(front: false) }
    func applicationDidChangeScreenParameters(_ note: Notification) { outside?.screensChanged() }
    func applicationWillTerminate(_ note: Notification) { WindowSeats.shared.isLeaving = true }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? { menu() }

    @objc nonisolated private func habitsChanged() {
        Task { @MainActor in
            outside?.habits()
            icon?.match()
        }
    }

    private func menu() -> NSMenu {
        DockMenu.make(computers.plop, doors: doors, quick: outside.map { outside in { outside.quick.open() } })
    }

    /// 서비스 메뉴의 "plop 에 맡기기". 고른 글은 한 줄 창에 인용으로, Finder 에서 고른 파일은 붙여 놓는다. 보내는 것은 사람이 한다.
    @objc func handOver(_ board: NSPasteboard, userData: String?, error: AutoreleasingUnsafeMutablePointer<NSString?>) {
        // 파일을 고르면 그 이름도 글로 함께 온다. 파일을 먼저 본다
        let files = board.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
        guard !files.isEmpty || board.string(forType: .string) != nil else { return }
        outside?.quick.open(citing: files.isEmpty ? board.string(forType: .string) : nil)
        if !files.isEmpty { computers.plop?.hand(files, to: .home) }
    }
}

private extension NSAppleEventDescriptor {
    var isAtLogin: Bool {
        eventID == AEEventID(kAEOpenApplication) && paramDescriptor(forKeyword: AEKeyword(keyAEPropData))?.enumCodeValue == OSType(keyAELaunchedAsLogInItem)
    }
}

private extension NSMenu {
    func freshen() {
        for menu in items.compactMap(\.submenu) { menu.delegate?.menuNeedsUpdate?(menu) }
    }
}
