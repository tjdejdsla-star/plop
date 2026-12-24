// Mac 앱 안의 손. 누르는 순서를 정하는 쪽(tools/press/press.py)이 시키는 대로 보고, 누르고, 답한다.
// 마우스와 글쇠는 이 앱의 창에만 보낸다. 쓰는 사람의 마우스는 움직이지 않는다.
import AppKit

@_cdecl("press_start") public func pressStart() { MainActor.assumeIsolated { Hand.one.start() } }
@_cdecl("press_note") public func pressNote(_ what: NSString) {
    let words = what as String
    DispatchQueue.main.async { MainActor.assumeIsolated { Hand.one.notes.append(words) } }
}
@_cdecl("press_menu") public func pressMenu(_ menu: NSMenu) -> Bool { MainActor.assumeIsolated { Hand.one.took(menu) } }

@MainActor final class Hand {
    static let one = Hand()
    var notes: [String] = []
    private var tree = Tree()
    private var menu: NSMenu?
    private var line: Int32 = -1
    private let pulse = Pulse()
    fileprivate var reads = 0
    fileprivate var readTime = Duration.zero

    func start() {
        NSApp.setValue(true, forKey: "accessibilityEnhancedUserInterface", orAttribute: "AXEnhancedUserInterface")
        let port = UInt16(ProcessInfo.processInfo.environment["PRESS_PORT"] ?? "") ?? 0
        line = Self.connect(port)
        guard line >= 0 else { exit(3) }
        pulse.start()
        Task {
            // 창이 뜨고 나무가 읽힐 때까지
            for _ in 0..<200 where Tree.windows.isEmpty || read().nodes.count < 2 {
                unhide()
                try? await Task.sleep(for: .milliseconds(20))
            }
            tell(["hello": ProcessInfo.processInfo.environment["PRESS_WHO"] ?? "", "window": Tree.windows.first?.windowNumber ?? 0])
            let line = line
            Thread { Self.listen(line) }.start()
        }
    }

    /// 묶음 앱은 숨은 채로 켜질 때가 있다. 앞에 나서지 않고 창만 꺼낸다(창은 배경 그림 뒤에 있다).
    private func unhide() {
        if NSApp.isHidden { NSApp.unhideWithoutActivation() }
        NSApp.windows.first?.orderFrontRegardless()
    }

    private nonisolated static func connect(_ port: UInt16) -> Int32 {
        let line = socket(AF_INET, SOCK_STREAM, 0)
        var there = sockaddr_in()
        there.sin_family = sa_family_t(AF_INET)
        there.sin_port = port.bigEndian
        there.sin_addr.s_addr = inet_addr("127.0.0.1")
        let size = socklen_t(MemoryLayout<sockaddr_in>.size)
        let done = withUnsafePointer(to: &there) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { Darwin.connect(line, $0, size) } }
        return done == 0 ? line : -1
    }

    /// 한 줄에 하나씩 시키는 말이 온다. 줄이 끊기면 할 일이 끝난 것이다.
    private nonisolated static func listen(_ line: Int32) {
        var left = Data()
        var piece = [UInt8](repeating: 0, count: 65536)
        while true {
            let count = recv(line, &piece, piece.count, 0)
            guard count > 0 else { exit(0) }
            left.append(contentsOf: piece[0..<count])
            while let end = left.firstIndex(of: 10) {
                let order = Data(left[left.startIndex..<end])
                left = Data(left[(end + 1)...])
                DispatchQueue.main.async { Task { @MainActor in await Hand.one.take(order) } }
            }
        }
    }

    private func take(_ order: Data) async {
        guard let order = (try? JSONSerialization.jsonObject(with: order)) as? [String: Any], let name = order["do"] as? String else { return tell(["error": "알 수 없는 말"]) }
        for _ in 0..<40 where Tree.windows.isEmpty {
            unhide()
            try? await Task.sleep(for: .milliseconds(25))
        }
        tell(await run(name, order))
    }

    private func tell(_ answer: [String: Any]) {
        guard var data = try? JSONSerialization.data(withJSONObject: answer) else { return }
        data.append(10)
        data.withUnsafeBytes { bytes in
            var sent = 0
            while sent < bytes.count {
                let count = send(line, bytes.baseAddress! + sent, bytes.count - sent, 0)
                guard count > 0 else { exit(0) }
                sent += count
            }
        }
    }

    private func run(_ name: String, _ order: [String: Any]) async -> [String: Any] {
        func number(_ key: String) -> CGFloat { CGFloat((order[key] as? NSNumber)?.doubleValue ?? 0) }
        let spot = CGPoint(x: number("x"), y: number("y"))
        let window = Tree.windows.indices.contains(Int(number("w"))) ? Tree.windows[Int(number("w"))] : Tree.windows.first
        guard let window else { return ["error": "창이 없어요"] }
        switch name {
        case "look": return look()
        case "settle": return await settle(least: number("least"), most: number("most"))
        case "tap":
            menu = nil
            pulse.reset()
            await tap(spot, in: window, times: max(1, Int(number("n"))))
        case "right": menu = nil; pulse.reset(); await rightTap(spot, in: window)
        case "pick": return pick(order["k"] as? [Int] ?? [])
        case "push":
            pulse.reset()
            let at = Int(number("i"))
            guard tree.things.indices.contains(at) else { return ["error": "그런 마디가 없어요"] }
            return ["ok": spoken(tree.things[at]).accessibilityPerformPress?() ?? false]
        case "key": pulse.reset(); key(UInt16(number("code")), order["text"] as? String ?? "", order["mods"] as? [String] ?? [], in: window)
        case "type": return type(order["text"] as? String ?? "", in: window)
        case "scroll": return scroll(Int(number("z")), to: CGPoint(x: number("x"), y: number("y")))
        case "wheel": wheel(spot, by: Int32(number("by")), in: window)
        case "drag": pulse.reset(); await drag(spot, to: CGPoint(x: number("x2"), y: number("y2")), in: window)
        case "hover": hover(spot, in: window)
        case "hit": return hit(spot, in: window)
        case "rest", "again":
            shut()
            // 화면이 기억해 둔 것(고른 거르개, 펼친 묶음)도 처음으로
            if name == "again" { UserDefaults.standard.removePersistentDomain(forName: Bundle.main.bundleIdentifier ?? "") }
            NotificationCenter.default.post(name: Notification.Name("press." + name), object: nil)
        case "bye": exit(0)
        default: return ["error": "모르는 말 \(name)"]
        }
        return ["ok": true]
    }
}

// MARK: 보기

private extension Hand {
    /// 나무를 읽는 동안은 앱이 멈춘 것이 아니라 우리가 붙잡은 것이다.
    func read() -> Tree {
        let start = ContinuousClock.now
        let tree = pulse.without { Tree.read() }
        (reads, readTime) = (reads + 1, readTime + (ContinuousClock.now - start))
        return tree
    }

    func look() -> [String: Any] {
        tree = read()
        defer { notes = [] }
        let board = NSPasteboard.general
        return [
            "nodes": tree.nodes, "notes": notes, "stall": pulse.worst, "copied": board.string(forType: .string) ?? "", "copies": board.changeCount,
            "windows": Tree.windows.map { ["n": $0.windowNumber, "w": $0.frame.width, "h": $0.frame.height, "title": $0.title, "class": $0.className, "level": $0.level.rawValue] as [String: Any] },
            "menu": menu.map(Self.lines) ?? [], "read": readTime / Double(max(reads, 1)) / .milliseconds(1),
        ]
    }

    /// 보이는 것이 잠깐(0.2초) 그대로일 때까지 기다렸다가 본다.
    func settle(least: CGFloat, most: CGFloat) async -> [String: Any] {
        let start = ContinuousClock.now
        var last = 0, since = start
        while ContinuousClock.now - start < .milliseconds(Int(most)) {
            let now = read().trace.finalize()
            if now != last { (last, since) = (now, .now) }
            if ContinuousClock.now - start > .milliseconds(Int(least)), ContinuousClock.now - since > .milliseconds(200) { break }
            try? await Task.sleep(for: .milliseconds(40))
        }
        return look()
    }

    /// 그 자리의 맨 앞에 있는 것.
    func hit(_ spot: CGPoint, in window: NSWindow) -> [String: Any] {
        guard let view = window.contentView else { return [:] }
        let there = CGPoint(x: window.frame.minX + spot.x, y: window.frame.maxY - spot.y)
        guard let found = spoken(view).accessibilityHitTest?(there) ?? nil else { return ["i": -1] }
        return ["i": tree.things.firstIndex { $0 === found as AnyObject } ?? -1, "l": plain(spoken(found).accessibilityLabel?())]
    }

    static func lines(_ menu: NSMenu) -> [[String: Any]] {
        menu.items.enumerated().compactMap { index, item in
            item.isSeparatorItem || item.isSectionHeader || item.title.isEmpty ? nil
                : ["k": index, "l": item.title, "e": item.isEnabled, "c": item.state == .on, "more": item.submenu.map(lines) ?? []]
        }
    }
}

// MARK: 누르기

private extension Hand {
    /// 사람의 손가락만큼은 눌렀다 뗀다. 한순간에 눌렀다 떼면 누르는 손짓(onTapGesture)이 알아채지 못한다.
    static let hold = Duration.milliseconds(40)

    func tap(_ spot: CGPoint, in window: NSWindow, times: Int) async {
        hover(spot, in: window)
        for time in 1...times {
            mouse(.leftMouseDown, spot, in: window, time)
            try? await Task.sleep(for: Self.hold)
            mouse(.leftMouseUp, spot, in: window, time)
        }
    }

    func rightTap(_ spot: CGPoint, in window: NSWindow) async {
        mouse(.rightMouseDown, spot, in: window)
        try? await Task.sleep(for: Self.hold)
        // 메뉴가 뜨면 떼는 것은 메뉴가 받는다. 아래의 줄에는 가지 않게 화면 밖에서 뗀다
        mouse(.rightMouseUp, menu == nil ? spot : CGPoint(x: -40, y: -40), in: window)
    }

    func hover(_ spot: CGPoint, in window: NSWindow) { mouse(.mouseMoved, spot, in: window) }

    func drag(_ from: CGPoint, to: CGPoint, in window: NSWindow) async {
        mouse(.leftMouseDown, from, in: window)
        for step in 1...12 {
            let part = CGFloat(step) / 12
            mouse(.leftMouseDragged, CGPoint(x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part), in: window)
            try? await Task.sleep(for: .milliseconds(16))
        }
        mouse(.leftMouseUp, to, in: window)
    }

    func mouse(_ kind: NSEvent.EventType, _ spot: CGPoint, in window: NSWindow, _ clicks: Int = 1) {
        guard let event = NSEvent.mouseEvent(
            with: kind, location: CGPoint(x: spot.x, y: window.frame.height - spot.y), modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
            eventNumber: 0, clickCount: kind == .mouseMoved ? 0 : clicks, pressure: [.leftMouseUp, .rightMouseUp, .mouseMoved].contains(kind) ? 0 : 1
        ) else { return }
        NSApp.postEvent(event, atStart: false)
    }

    func wheel(_ spot: CGPoint, by far: Int32, in window: NSWindow) {
        guard let turn = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: far, wheel2: 0, wheel3: 0) else { return }
        turn.location = CGPoint(x: window.frame.minX + spot.x, y: (NSScreen.screens.first?.frame.height ?? 0) - window.frame.maxY + spot.y)
        if let event = NSEvent(cgEvent: turn) { window.sendEvent(event) }
    }

    func scroll(_ at: Int, to spot: CGPoint) -> [String: Any] {
        guard tree.scrolls.indices.contains(at) else { return ["error": "그런 두루마리가 없어요"] }
        let view = tree.scrolls[at]
        let whole = view.documentView?.frame.size ?? .zero
        let seen = view.contentView.bounds.size
        // 위 막대에 가려지는 만큼은 0 보다 위에 있다
        let top = -view.contentInsets.top
        view.contentView.scroll(to: CGPoint(x: min(max(0, spot.x), max(0, whole.width - seen.width)), y: min(max(top, spot.y), max(top, whole.height - seen.height + view.contentInsets.bottom))))
        view.reflectScrolledClipView(view.contentView)
        return ["y": Double(view.contentView.bounds.minY), "x": Double(view.contentView.bounds.minX)]
    }

    func key(_ code: UInt16, _ text: String, _ mods: [String], in window: NSWindow) {
        var flags: NSEvent.ModifierFlags = []
        for mod in mods { flags.formUnion(["cmd": .command, "shift": .shift, "opt": .option, "ctrl": .control][mod] ?? []) }
        for kind in [NSEvent.EventType.keyDown, .keyUp] {
            guard let event = NSEvent.keyEvent(
                with: kind, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: false, keyCode: code
            ) else { continue }
            // 앞에 나와 있지 않은 앱에는 메뉴 막대의 단축키가 돌아가지 않아 메뉴에 바로 묻는다. 창이 받은 것을 또 보내면 두 번 눌린다(여닫는 단추가 제자리로 돌아온다)
            if kind == .keyDown, flags.contains(.command) || flags.contains(.control), window.performKeyEquivalent(with: event) || NSApp.mainMenu?.performKeyEquivalent(with: event) == true { return }
            NSApp.postEvent(event, atStart: false)
        }
    }

    /// 초점이 있는 입력칸에 글을 넣는다. 글쇠로 치면 쓰는 사람의 입력기(한글, 영문)에 따라 다른 글이 들어간다.
    func type(_ text: String, in window: NSWindow) -> [String: Any] {
        guard let box = window.firstResponder as? NSTextView else { return ["ok": false] }
        box.insertText(text, replacementRange: NSRange(location: NSNotFound, length: 0))
        return ["ok": true]
    }

    private func shut() {
        guard let menu else { return }
        let owner = menu.delegate
        self.menu = nil
        owner?.menuDidClose?(menu)
    }

    /// way 는 몇 번째 줄인가. 하위 메뉴면 그 안의 차례가 이어진다.
    func pick(_ way: [Int]) -> [String: Any] {
        guard let last = way.last, let whole = menu else { return ["ok": false] }
        var menu = whole
        for index in way.dropLast() {
            guard menu.items.indices.contains(index), let inner = menu.items[index].submenu else { return ["ok": false] }
            menu = inner
        }
        guard menu.items.indices.contains(last) else { return ["ok": false] }
        pulse.reset()
        // 메뉴는 닫힌 다음에 고른 일을 한다. 닫혔다고 알리지 않으면 그다음 누름이 먹히지 않는다
        shut()
        menu.performActionForItem(at: last)
        return ["ok": true]
    }
}

extension Hand {
    fileprivate func took(_ menu: NSMenu) -> Bool {
        menu.delegate?.menuNeedsUpdate?(menu)
        menu.update()
        menu.delegate?.menuWillOpen?(menu)
        self.menu = menu
        return true
    }
}

private extension NSApplication {
    /// SwiftUI 는 화면 읽기가 켜져 있을 때만 접근성 나무를 짓는다. 이 앱에게만 켜진 것으로 알린다.
    func setValue(_ value: Any, forKey: String, orAttribute name: String) {
        perform(NSSelectorFromString("accessibilitySetValue:forAttribute:"), with: value, with: name)
    }
}

/// 메인 스레드가 얼마나 오래 답하지 않았나(ms). 누른 뒤 가장 길게 멈춘 만큼.
final class Pulse: @unchecked Sendable {
    private let lock = NSLock()
    private var most = 0.0
    private var sent: UInt64?

    var worst: Double {
        lock.lock(); defer { lock.unlock() }
        return max(most, sent.map { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - $0) / 1e6 } ?? 0)
    }

    func reset() { lock.lock(); most = 0; lock.unlock() }

    func without<T>(_ body: () -> T) -> T {
        lock.lock()
        if let sent { most = max(most, Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - sent) / 1e6) }
        lock.unlock()
        defer {
            lock.lock()
            if sent != nil { sent = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
            lock.unlock()
        }
        return body()
    }

    func start() {
        let thread = Thread { [self] in
            while true {
                lock.lock()
                let waiting = sent != nil
                if !waiting { sent = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
                lock.unlock()
                if !waiting { DispatchQueue.main.async { [self] in back() } }
                usleep(5000)
            }
        }
        thread.qualityOfService = .userInteractive
        thread.start()
    }

    private func back() {
        lock.lock(); defer { lock.unlock() }
        if let sent { most = max(most, Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - sent) / 1e6) }
        sent = nil
    }
}
