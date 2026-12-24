import AppKit
import PlopDesign
import PlopScreens
import SwiftUI

/// 따로 띄워 둔 스레드 창들. 어느 스레드를 어디에 띄웠는지 적어 두었다가, 앱을 다시 켜면 그 자리에 다시 띄운다.
final class WindowSeats {
    struct Seat: Codable, Equatable {
        let thread: Int
        var frame: CGRect?
        /// 마지막으로 앞에 있던 창.
        var isFront = false
    }

    static let shared: WindowSeats = {
        #if DEBUG
        // 시험하느라 화면을 정해 켰으면 남기지 않는다
        if Trial.place != nil || Shot.current != nil { return WindowSeats(nil) }
        #endif
        return WindowSeats(.standard)
    }()

    private(set) var seats: [Seat] { didSet { if seats != oldValue { save() } } }
    /// 다시 띄우는 중인 스레드.
    private var returning: Set<Int> = []
    private var isBack = false
    /// 앱이 끝나며 닫히는 창은 사람이 닫은 것이 아니다.
    var isLeaving = false
    private let kept: UserDefaults?
    private static let key = "window.seats"

    init(_ kept: UserDefaults?) {
        self.kept = kept
        seats = kept?.data(forKey: Self.key).flatMap { try? JSONDecoder().decode([Seat].self, from: $0) } ?? []
    }

    /// 지난번에 띄워 둔 것 가운데 아직 있는 스레드. 켤 때 한 번만 준다. 앞에 있던 것이 마지막이다.
    func takeBack(among threads: Set<Int>) -> [Int] {
        guard !isBack else { return [] }
        isBack = true
        seats.removeAll { !threads.contains($0.thread) }
        let ids = seats.filter { !$0.isFront }.map(\.thread) + seats.filter(\.isFront).map(\.thread)
        returning = Set(ids)
        return ids
    }

    func frame(_ thread: Int) -> CGRect? { seats.first { $0.thread == thread }?.frame }

    func open(_ thread: Int) { if !seats.contains(where: { $0.thread == thread }) { seats.append(Seat(thread: thread)) } }

    func close(_ thread: Int) { if !isLeaving { seats.removeAll { $0.thread == thread } } }

    func move(_ thread: Int, to frame: CGRect) { edit(thread) { $0.frame = frame } }

    /// nil 은 큰 창.
    func front(_ thread: Int?) {
        guard returning.isEmpty, !isLeaving else { return }
        seats = seats.map { Seat(thread: $0.thread, frame: $0.frame, isFront: $0.thread == thread) }
    }

    /// 다시 띄운 창이 다 섰다. 큰 창이 앞에 있었으면 그 뒤로 보낸다.
    func settle(_ thread: Int, _ window: NSWindow) {
        guard returning.remove(thread) != nil, !seats.contains(where: { $0.isFront }), let main = Self.main, main.isVisible, !main.isMiniaturized else { return }
        let wasKey = window.isKeyWindow
        window.order(.below, relativeTo: main.windowNumber)
        if wasKey { main.makeKey() }
    }

    static var main: NSWindow? { NSApp.windows.first { $0.identifier?.rawValue.hasPrefix(MacRoot.name) == true } }

    private func edit(_ thread: Int, _ change: (inout Seat) -> Void) {
        guard !isLeaving, let at = seats.firstIndex(where: { $0.thread == thread }) else { return }
        change(&seats[at])
    }

    private func save() { if let data = try? JSONEncoder().encode(seats) { kept?.set(data, forKey: Self.key) } }
}

/// 창이 앉은 자리를 살핀다. thread 가 nil 이면 큰 창이고, 앞에 있는지만 적는다.
struct SeatWatch: NSViewRepresentable {
    let thread: Int?

    func makeNSView(context: Context) -> Watcher { Watcher(thread) }
    func updateNSView(_ view: Watcher, context: Context) {}

    final class Watcher: NSView {
        private let thread: Int?
        private var isSeated = false
        private var seats: WindowSeats { .shared }

        init(_ thread: Int?) {
            self.thread = thread
            super.init(frame: .zero)
        }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            let center = NotificationCenter.default
            center.removeObserver(self)
            guard let window else { return }
            center.addObserver(self, selector: #selector(cameFront), name: NSWindow.didBecomeMainNotification, object: window)
            guard let thread else { return }
            seats.open(thread)
            center.addObserver(self, selector: #selector(closing), name: NSWindow.willCloseNotification, object: window)
            for name in [NSWindow.didMoveNotification, NSWindow.didResizeNotification, NSWindow.didEndLiveResizeNotification] {
                center.addObserver(self, selector: #selector(moved), name: name, object: window)
            }
            // 처음 크기는 시스템이 정한다. 그 뒤에 옮겨야 남는다
            DispatchQueue.main.async { [weak self, weak window] in
                guard let self, let window, self.window === window else { return }
                if let frame = seats.frame(thread), NSScreen.screens.contains(where: { $0.visibleFrame.insetBy(dx: 40, dy: 40).intersects(frame) }) {
                    window.setFrame(window.constrainFrameRect(frame, to: nil), display: true)
                }
                isSeated = true
                seats.settle(thread, window)
            }
        }

        @objc private func cameFront() { seats.front(thread) }

        @objc private func moved() {
            guard isSeated, let thread, let window, !window.inLiveResize, !window.isMiniaturized, !window.styleMask.contains(.fullScreen) else { return }
            seats.move(thread, to: window.frame)
        }

        @objc private func closing() { if let thread { seats.close(thread) } }
    }
}
