#if os(macOS)
import AppKit
import Carbon.HIToolbox
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 권한을 켜러 갈 때. 시스템 설정을 열고, 그 창만 밝게 둔 채 나머지를 어둡게 하고 무엇을 누를지 한 줄로 말한다.
///
/// 어두운 판은 누르기를 막지 않고, 시스템 설정의 창에서는 테두리가 놓인 자리만 본다. 자리를 모르면 어둡게 하지 않는다.
/// 켜지거나, 다른 앱으로 가거나, esc 를 누르거나, 90초가 지나면 저절로 걷힌다.
final class DoorLight {
    /// `done` 은 켜져서 plop 이 다시 앞에 왔을 때 불린다.
    static func show(_ door: Access.Door, _ plop: Plop, done: @escaping () -> Void) {
        now?.end()
        let light = DoorLight(door, plop, done)
        now = light
        light.start()
    }

    private static var now: DoorLight?
    private static let settings = "com.apple.systempreferences"

    private let door: Access.Door
    private let plop: Plop
    private let done: () -> Void
    private var veils: [(panel: NSPanel, veil: Veil)] = []
    private var tasks: [Task<Void, Never>] = []
    private var ear: (any NSObjectProtocol)?
    private var escape: EscapeKey?
    private let isCalm = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion

    private init(_ door: Access.Door, _ plop: Plop, _ done: @escaping () -> Void) {
        self.door = door
        self.plop = plop
        self.done = done
    }

    private func start() {
        tasks.append(Task {
            // 열지 못한 까닭은 가게가 알림으로 말한다
            guard await plop.open(access: door).value, !Task.isCancelled else { return end() }
            lay()
            tasks.append(Task { await follow() })
            tasks.append(Task { await wait() })
        })
    }

    private func lay() {
        for screen in NSScreen.screens {
            let panel = NSPanel(contentRect: screen.frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
            let veil = Veil(isDim: !NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency)
            panel.contentView = veil
            panel.isOpaque = false
            panel.backgroundColor = .clear
            panel.hasShadow = false
            panel.ignoresMouseEvents = true
            panel.appearance = NSApp.mainWindow?.effectiveAppearance
            panel.level = .floating
            panel.hidesOnDeactivate = false
            panel.isReleasedWhenClosed = false
            panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
            panel.setFrame(screen.frame, display: true)
            panel.alphaValue = isCalm ? 1 : 0
            panel.orderFrontRegardless()
            if !isCalm { panel.animator().alphaValue = 1 }
            veils.append((panel, veil))
        }
        ear = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { [weak self] note in
            // 암호를 묻는 창은 앱으로 치지 않는다
            guard let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication, app.activationPolicy == .regular else { return }
            let leaves = app.bundleIdentifier != "com.apple.systempreferences"
            MainActor.assumeIsolated { if leaves { self?.end() } }
        }
        escape = EscapeKey { [weak self] in self?.end() }
    }

    /// 시스템 설정의 창을 따라간다. 보이던 창이 닫히면 끝낸다.
    private func follow() async {
        var id: CGWindowID?, misses = 0
        while !Task.isCancelled {
            if let window = SettingsWindow.find(Self.settings, id) {
                (id, misses) = (window.id, 0)
                for (panel, veil) in veils { (veil.words, veil.hole) = (words, panel.convertFromScreen(window.frame)) }
            } else {
                misses += 1
                // 처음 묻는 것이면 시스템 설정 대신 macOS 의 물음 창이 떠 있다
                if id == nil, misses == 10 { for (_, veil) in veils { veil.words = say("macOS 가 띄운 창에서 이어 주세요") } }
                for (_, veil) in veils { veil.hole = nil }
                if id != nil, misses > 12 { return end() }
            }
            try? await Task.sleep(for: .milliseconds(id == nil ? 150 : 40))
        }
    }

    /// macOS 는 켜졌다고 알려 주지 않는다. 1초마다 묻는다.
    private func wait() async {
        for _ in 0..<90 {
            try? await Task.sleep(for: .seconds(1))
            guard !Task.isCancelled else { return }
            await plop.settings.access.reload()
            guard !Task.isCancelled else { return }
            if plop.settings.access.value?.isOpen(door) == true {
                end()
                NSApp.activate()
                return done()
            }
        }
        end()
    }

    private func end() {
        tasks.forEach { $0.cancel() }
        tasks = []
        if let ear { NSWorkspace.shared.notificationCenter.removeObserver(ear) }
        ear = nil
        escape = nil
        for (panel, _) in veils {
            guard !isCalm else { panel.orderOut(nil); continue }
            Task {
                await NSAnimationContext.runAnimationGroup {
                    $0.duration = 0.18
                    panel.animator().alphaValue = 0
                }
                panel.orderOut(nil)
            }
        }
        veils = []
        if Self.now === self { Self.now = nil }
    }

    /// 목록에 뜨는 이름으로 말한다.
    private var words: String {
        let access = plop.settings.access.value, name = Keyholder(access)?.name ?? "plop"
        if door == .accessibility, access?.isByHand == true {
            return say("‘\(access?.pressName ?? say("손쉬운 사용"))’에서 아래 + 를 눌러 ‘\(name)’ 항목을 더하고, 다룰 앱을 고르세요")
        }
        return name == "plop" ? say("plop 을 켜 주세요") : say("목록에서 ‘\(name)’ 스위치를 켜 주세요")
    }
}

/// 시스템 설정의 큰 창 하나. 이름이나 속은 읽지 않는다.
private struct SettingsWindow {
    let id: CGWindowID
    /// 왼쪽 아래가 0 인 화면 자리.
    let frame: CGRect

    static func find(_ app: String, _ last: CGWindowID?) -> SettingsWindow? {
        guard let owner = NSRunningApplication.runningApplications(withBundleIdentifier: app).first?.processIdentifier, let top = NSScreen.screens.first?.frame.maxY else { return nil }
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        let mine = all.compactMap { one -> SettingsWindow? in
            guard one[kCGWindowOwnerPID as String] as? pid_t == owner, one[kCGWindowLayer as String] as? Int == 0, let id = one[kCGWindowNumber as String] as? CGWindowID,
                let bounds = one[kCGWindowBounds as String] as? NSDictionary, let frame = CGRect(dictionaryRepresentation: bounds), frame.width > 300, frame.height > 200
            else { return nil }
            return SettingsWindow(id: id, frame: CGRect(x: frame.minX, y: top - frame.maxY, width: frame.width, height: frame.height))
        }
        return mine.first { $0.id == last } ?? mine.max { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }
    }
}

/// 화면 하나를 덮는 어두운 막. 밝은 자리와 그 곁의 한 줄.
final class Veil: NSView {
    private let shade = CAShapeLayer()
    private let label = NSHostingView(rootView: SpotWord(""))
    var words = "" { didSet { if words != oldValue { (label.rootView, needsLayout) = (SpotWord(words), true) } } }
    /// 막의 자리로 센 밝은 곳. 모르면 어둡게 하지 않는다.
    var hole: CGRect? { didSet { if hole != oldValue { needsLayout = true } } }

    init(isDim: Bool) {
        super.init(frame: .zero)
        wantsLayer = true
        shade.fillColor = NSColor.black.withAlphaComponent(0.42).cgColor
        shade.fillRule = .evenOdd
        shade.isHidden = !isDim
        layer?.addSublayer(shade)
        addSubview(label)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override func layout() {
        super.layout()
        let path = CGMutablePath()
        if let hole {
            path.addRect(bounds)
            path.addRoundedRect(in: hole, cornerWidth: min(26, hole.width / 2), cornerHeight: min(26, hole.height / 2))
        }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        (shade.frame, shade.path) = (bounds, path)
        CATransaction.commit()

        let size = label.fittingSize
        guard let hole, bounds.intersects(hole) else {
            // 창이 다른 화면에 있으면 말도 그 화면에서만
            label.isHidden = words.isEmpty || hole != nil || window?.screen != .main
            label.frame = CGRect(x: bounds.midX - size.width / 2, y: 90, width: size.width, height: size.height)
            return
        }
        label.isHidden = words.isEmpty || bounds.intersection(hole).width * 2 < hole.width
        // 창 아래, 자리가 없으면 위, 그것도 없으면 화면 아래쪽
        let below = hole.minY - 14 - size.height, above = hole.maxY + 14
        let y = below > 80 ? below : above + size.height < bounds.maxY - 30 ? above : 90
        label.frame = CGRect(x: min(max(hole.midX - size.width / 2, 12), bounds.maxX - size.width - 12), y: y, width: size.width, height: size.height)
    }
}

/// 시스템 설정이 앞에 있어도 듣는 esc. 이 길은 손쉬운 사용 허용이 없어도 된다.
private final class EscapeKey {
    private var key: EventHotKeyRef?
    private var ear: EventHandlerRef?
    private let press: () -> Void
    private nonisolated static let number: UInt32 = 2

    init(press: @escaping () -> Void) {
        self.press = press
        var kind = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, event, me in
            var id = EventHotKeyID()
            GetEventParameter(event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil, MemoryLayout<EventHotKeyID>.size, nil, &id)
            // 한 줄 창의 글쇠도 같은 길로 온다
            guard let me, id.id == EscapeKey.number else { return OSStatus(eventNotHandledErr) }
            Unmanaged<EscapeKey>.fromOpaque(me).takeUnretainedValue().press()
            return noErr
        }, 1, &kind, Unmanaged.passUnretained(self).toOpaque(), &ear)
        RegisterEventHotKey(UInt32(kVK_Escape), 0, EventHotKeyID(signature: 0x706C_6F70, id: Self.number), GetApplicationEventTarget(), 0, &key)
    }

    isolated deinit {
        if let key { UnregisterEventHotKey(key) }
        if let ear { RemoveEventHandler(ear) }
    }
}
#endif
