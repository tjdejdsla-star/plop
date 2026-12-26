import AppKit

/// 권한을 켜는 동안 지금 눌러야 할 창만 밝히고, 그 아래에 한 줄 안내를 붙인다: macOS 가 묻는 창이 떠 있으면 그 창, 아니면 시스템 설정.
/// 창의 자리는 누구나 알 수 있는 값(CGWindowList)으로 따라간다. 그 창의 내용은 읽지도 누르지도 않는다.
@MainActor
final class Guide {
    /// ask: 묻는 창에서 할 일, turn·note: 시스템 설정에서 할 일, on: 켜진 뒤
    struct Words { var ask = "", turn = "", note = "", on = "" }
    private enum Spot { case none, asker, settings }
    /// 화면에 보이는 창 하나. box 는 왼쪽 위가 0
    private struct Seen { let number: Int, layer: Int, pid: pid_t, box: CGRect }

    private static let settings = "com.apple.systempreferences"
    private static let asker = "universalAccessAuthWarn"   // 손쉬운 사용과 화면 기록을 묻는 창의 프로그램
    private let title = NSTextField(labelWithString: "")
    private let note = NSTextField(labelWithString: "")
    private let shade = Shade()
    private var panel: NSPanel?
    private var timer: Timer?
    private var words = Words()
    private var spot = Spot.none
    private var asked = false, on = false   // 묻는 창이 떴었나, 켠 것을 알아챘나
    private var idle = 0                    // 묻는 창이 닫힌 뒤 시스템 설정도 열리지 않은 채 흐른 틱
    private var lost = 0                    // 누를 창이 보이지 않은 채 흐른 틱
    private var denied = {}
    private var opened: Bool?               // 시스템 설정을 우리가 열었나. 첫 권한을 물을 때 한 번 보고 끝까지 기억한다
    private weak var ours: NSWindow?

    /// denied: 묻는 창에서 거부를 눌러 시스템 설정으로 가지 않았을 때
    func show(_ words: Words, beside window: NSWindow?, denied: @escaping () -> Void) {
        opened = opened ?? (Self.app() == nil)
        self.words = words
        self.denied = denied
        ours = window
        (asked, on, idle, lost) = (false, false, 0, 0)
        timer?.invalidate()
        timer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.follow() } }
    }

    /// 켠 것을 알아챘다. 잠깐 알리고 사라진다
    func done() {
        on = true
        shade.lift()
        write(words.on, "")
        let shown = timer
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { [weak self] in if self?.timer === shown { self?.hide() } }
    }

    func hide() {
        timer?.invalidate()
        timer = nil
        spot = .none
        panel?.orderOut(nil)
        shade.lift()
    }

    /// 마지막 권한까지 끝났다. 시스템 설정을 치우고, 우리가 연 것이면 닫는다. 무엇을 묻는 중이라 닫히지 않아도 가려져 있다
    func close() {
        hide()
        guard let opened else { return }
        Self.app()?.hide()
        if opened { Self.app()?.terminate() }
        self.opened = nil
    }

    private static func app() -> NSRunningApplication? { NSRunningApplication.runningApplications(withBundleIdentifier: settings).first }

    private func write(_ text: String, _ small: String) {
        if panel == nil { panel = make() } else if title.stringValue == text, note.stringValue == small { return }
        title.stringValue = text
        note.stringValue = small
        note.isHidden = small.isEmpty
        if let panel, let view = panel.contentView {
            let was = panel.frame, size = view.fittingSize
            panel.setFrame(NSRect(x: was.midX - size.width / 2, y: was.maxY - size.height, width: size.width, height: size.height), display: true)
        }
    }

    /// 앞에 있는 창부터. 층 20 부터는 Dock 과 메뉴 막대라 뺀다
    private static func seen() -> [Seen] {
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        return all.compactMap { info -> Seen? in
            func number(_ key: CFString) -> Int? { (info[key as String] as? NSNumber)?.intValue }
            guard let id = number(kCGWindowNumber), let layer = number(kCGWindowLayer), layer < 20, let pid = number(kCGWindowOwnerPID),
                  let box = (info[kCGWindowBounds as String] as? NSDictionary).flatMap({ CGRect(dictionaryRepresentation: $0) }) else { return nil }
            return Seen(number: id, layer: layer, pid: pid_t(pid), box: box)
        }
    }

    private static func biggest(_ all: [Seen], _ owner: (pid_t) -> Bool) -> Seen? {
        all.filter { $0.box.width > 200 && owner($0.pid) }.max { $0.box.width * $0.box.height < $1.box.width * $1.box.height }
    }

    /// 사람이 다른 앱을 보러 갔나: 그 창보다 앞에 다른 앱의 창이 있다. 암호를 묻는 창은 보통 앱이 아니라서 치지 않는다
    private static func away(from one: Seen, _ all: [Seen]) -> Bool {
        all.prefix { $0.number != one.number }.contains {
            $0.pid != one.pid && $0.pid != getpid() && NSRunningApplication(processIdentifier: $0.pid)?.activationPolicy == .regular
        }
    }

    private func follow() {
        let all = Self.seen(), app = Self.app()?.processIdentifier
        let question = on ? nil : Self.biggest(all) { NSRunningApplication(processIdentifier: $0)?.executableURL?.lastPathComponent == Self.asker }
        let list = Self.biggest(all) { $0 == app }
        asked = asked || question != nil
        // 둘 다 떠 있으면(묻는 창을 두고 시스템 설정을 따로 열었을 때) 앞에 있는 쪽이 지금 볼 창이다
        if let one = all.first(where: { $0.number == question?.number || $0.number == list?.number }) {
            if one.number == question?.number {
                stand(by: one, all, .asker, words.ask, "")
            } else {
                stand(by: one, all, .settings, on ? words.on : words.turn, on ? "" : words.note)
            }
        } else {
            spot = .none
            panel?.orderOut(nil)
            lost += 1
            if lost == 10 { shade.lift() }                     // 묻는 창에서 시스템 설정으로 넘어가는 동안은 어두운 채로 둔다
            idle = asked && !on && app == nil ? idle + 1 : 0   // 시스템 설정이 켜지는 중이면 기다린다
            if idle == 8 { hide(); denied() }
        }
    }

    private func stand(by one: Seen, _ all: [Seen], _ now: Spot, _ text: String, _ small: String) {
        (idle, lost) = (0, 0)
        write(text, small)
        guard let panel, let top = NSScreen.screens.first?.frame.maxY else { return }
        let box = NSRect(x: one.box.minX, y: top - one.box.maxY, width: one.box.width, height: one.box.height)
        let screen = NSScreen.screens.first { $0.frame.intersects(box) }?.visibleFrame ?? box, size = panel.frame.size
        let under = box.minY - size.height - 10
        panel.setFrameOrigin(NSPoint(x: box.midX - size.width / 2, y: under > screen.minY ? under : box.minY + 14))
        panel.level = NSWindow.Level(rawValue: max(NSWindow.Level.floating.rawValue, one.layer + 1))
        if on || Self.away(from: one, all) { shade.lift() } else { shade.lie(under: one.number, level: one.layer, next: all.drop { $0.number != one.number }.dropFirst().first?.number) }
        guard now != spot else { return }
        spot = now
        panel.orderFrontRegardless()
        if now == .settings { aside(box, screen) }
    }

    /// 우리 창은 가려지지 않게 옆으로 비켜선다
    private func aside(_ box: NSRect, _ screen: NSRect) {
        guard let ours, ours.isVisible, ours.frame.intersects(box) else { return }
        let size = ours.frame.size, left = box.minX - screen.minX >= screen.maxX - box.maxX
        let x = left ? max(screen.minX + 8, box.minX - size.width - 16) : min(screen.maxX - size.width - 8, box.maxX + 16)
        ours.setFrame(NSRect(x: x, y: min(max(box.midY - size.height / 2, screen.minY), screen.maxY - size.height), width: size.width, height: size.height), display: true, animate: true)
    }

    private func make() -> NSPanel {
        title.font = .systemFont(ofSize: 14, weight: .semibold)
        note.font = .systemFont(ofSize: 12)
        note.textColor = .secondaryLabelColor
        let words = NSStackView(views: [title, note])
        words.orientation = .vertical
        words.alignment = .leading
        words.spacing = 1
        // 시스템에 앱 아이콘을 물으면(applicationIconImage) 막 켜져 바쁜 Mac 에서는 창이 1분 가까이 굳은 적이 있다. 품고 있는 그림을 바로 쓴다
        let icon = NSImageView(image: Bundle.main.image(forResource: "AppIcon") ?? NSImage())
        icon.setFrameSize(NSSize(width: 34, height: 34))
        icon.widthAnchor.constraint(equalToConstant: 34).isActive = true
        icon.heightAnchor.constraint(equalToConstant: 34).isActive = true
        let row = NSStackView(views: [icon, words])
        row.spacing = 9
        row.edgeInsets = NSEdgeInsets(top: 11, left: 13, bottom: 11, right: 18)
        let paper = Paper()
        row.translatesAutoresizingMaskIntoConstraints = false
        paper.addSubview(row)
        NSLayoutConstraint.activate([row.leadingAnchor.constraint(equalTo: paper.leadingAnchor), row.trailingAnchor.constraint(equalTo: paper.trailingAnchor),
                                     row.topAnchor.constraint(equalTo: paper.topAnchor), row.bottomAnchor.constraint(equalTo: paper.bottomAnchor)])

        let panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.contentView = paper
        panel.level = .floating
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.ignoresMouseEvents = true
        panel.hidesOnDeactivate = false
        panel.collectionBehavior = [.canJoinAllSpaces, .canJoinAllApplications, .fullScreenAuxiliary]
        return panel
    }
}

/// 누를 창 바로 아래에 깔리는 옅은 어둠. 창을 옮겨도 어긋나지 않고, 누르는 것은 그대로 지나간다
@MainActor
private final class Shade {
    private var sheets: [NSPanel] = []

    /// next: 지금 그 창 바로 뒤에 있는 창. 우리 것이면 제자리다
    func lie(under window: Int, level: Int, next: Int?) {
        let fresh = sheets.isEmpty
        if fresh { sheets = NSScreen.screens.map { Self.sheet($0.frame) } }
        guard fresh || !sheets.contains(where: { $0.windowNumber == next }) else { return }
        for sheet in sheets {
            sheet.level = NSWindow.Level(rawValue: level)
            sheet.order(.below, relativeTo: window)
        }
        if fresh { Self.fade(sheets, to: 1) {} }
    }

    func lift() {
        guard !sheets.isEmpty else { return }
        let old = sheets
        sheets = []
        Self.fade(old, to: 0) { old.forEach { $0.orderOut(nil) } }
    }

    private static func fade(_ sheets: [NSPanel], to alpha: CGFloat, _ end: @escaping @MainActor () -> Void) {
        NSAnimationContext.runAnimationGroup({ $0.duration = 0.22; sheets.forEach { $0.animator().alphaValue = alpha } }, completionHandler: { MainActor.assumeIsolated(end) })
    }

    private static func sheet(_ frame: NSRect) -> NSPanel {
        let sheet = NSPanel(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        sheet.backgroundColor = NSColor(white: 0, alpha: 0.36)
        sheet.isOpaque = false
        sheet.hasShadow = false
        sheet.ignoresMouseEvents = true
        sheet.hidesOnDeactivate = false
        sheet.alphaValue = 0
        sheet.collectionBehavior = [.canJoinAllSpaces, .canJoinAllApplications, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        return sheet
    }
}

/// 둥근 종이 한 장. 밝고 어두운 화면을 따라간다
private final class Paper: NSView {
    override func draw(_ dirty: NSRect) {
        let shape = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: 15, yRadius: 15)
        Setup.paper.setFill()
        shape.fill()
        NSColor.separatorColor.setStroke()
        shape.stroke()
    }
}
