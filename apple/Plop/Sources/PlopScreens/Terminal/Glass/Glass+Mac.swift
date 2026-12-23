#if os(macOS)
import AppKit
import PlopDesign
import SwiftUI

/// Mac 의 터미널 글 상자. 굴리는 것은 시스템 것이라 손맛이 다른 화면과 같다.
struct TermGlass: NSViewRepresentable {
    let session: Term.Session
    let isDark: Bool
    let size: CGFloat

    func makeNSView(context: Context) -> TermScroll { TermScroll(session) }

    func updateNSView(_ scroll: TermScroll, context: Context) {
        scroll.session.pane.face = Term.Face(size: size, scale: scroll.window?.backingScaleFactor ?? 2, isDark: isDark)
        scroll.fit()
    }
}

final class TermScroll: NSScrollView {
    let session: Term.Session
    private let pad: TermPad
    private var pane: Term.Pane { session.pane }
    /// 늘 맨 끝을 따라가나. 위로 굴리면 멈추고 끝까지 내리면 다시 따라간다.
    private var follows = true
    private var isMoving = false
    private var seen: CGFloat = 0
    private var turned: CGFloat = 0

    init(_ session: Term.Session) {
        self.session = session
        pad = TermPad(session)
        super.init(frame: .zero)
        drawsBackground = false
        hasVerticalScroller = true
        scrollerStyle = .overlay
        autohidesScrollers = true
        documentView = pad
        contentView.postsBoundsChangedNotifications = true
        NotificationCenter.default.addObserver(self, selector: #selector(moved), name: NSView.boundsDidChangeNotification, object: contentView)
        session.toEnd = { [weak self] in self?.goToEnd() }
        session.reveal = { [weak self] in self?.reveal($0) }
        pane.want = { [weak self] in self?.want ?? .tail(24) }
        pane.placed = { [weak self] in self?.place($0, $1) }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override func setFrameSize(_ size: NSSize) {
        super.setFrameSize(size)
        fit()
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        if let scale = window?.backingScaleFactor { pane.face.scale = scale }
    }

    func fit() {
        session.fit(contentSize)
        stretch()
    }

    private var want: Term.Want {
        let count = Int((contentSize.height / pane.measure.height).rounded(.up)) + 2
        if follows { return .tail(count) }
        let first = pane.spot(at: contentView.bounds.origin).line
        return .lines(max(0, first - 1)..<first + count)
    }

    private func stretch() { pad.setFrameSize(NSSize(width: contentSize.width, height: pane.room(in: contentSize.height))) }

    private func place(_ old: Term.Frame, _ new: Term.Frame) {
        isMoving = true
        defer { isMoving = false }
        let y = contentView.bounds.minY
        stretch()
        if follows || old.modes.isOther != new.modes.isOther {
            follows = true
            move(to: pad.frame.height - contentSize.height)
        } else if new.oldest != old.oldest {
            move(to: y - CGFloat(new.oldest - old.oldest) * pane.measure.height)
        }
    }

    private func move(to y: CGFloat) {
        let y = min(max(0, y), max(0, pad.frame.height - contentSize.height))
        guard abs(contentView.bounds.minY - y) > 0.1 else { return }
        contentView.setBoundsOrigin(NSPoint(x: 0, y: y))
        reflectScrolledClipView(contentView)
    }

    @objc private func moved() {
        // 위로 갈 때는 조금만 움직여도 놓아준다. 반 줄을 넘어야 놓으면 천천히 굴리는 손이 끝에 붙들린다
        let isUp = contentView.bounds.minY < seen
        seen = contentView.bounds.minY
        guard !isMoving else { return }
        follows = contentView.bounds.maxY >= pad.frame.height - (isUp ? 0.5 : pane.measure.height * 0.5)
        pane.refresh()
    }

    private func goToEnd() {
        guard !follows else { return }
        follows = true
        pane.refresh()
    }

    private func reveal(_ line: Int) {
        let box = pane.rect(line, 0..<1)
        if contentView.bounds.insetBy(dx: 0, dy: box.height).intersects(box) { return pane.refresh() }
        follows = false
        move(to: box.midY - contentSize.height / 2)
        pane.refresh()
    }

    /// 되감을 것이 없는 화면에서는 앱이 스스로 굴린다.
    override func scrollWheel(with event: NSEvent) {
        guard session.listensToWheel, !event.modifierFlags.contains(.shift) else { return super.scrollWheel(with: event) }
        if event.phase == .began { turned = 0 }
        turned -= event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / pane.measure.height : event.scrollingDeltaY * 3
        let lines = Int(turned.rounded(.towardZero))
        turned -= CGFloat(lines)
        session.wheel(lines, at: pad.convert(event.locationInWindow, from: nil))
    }

    override func magnify(with event: NSEvent) { TermSize.stretch(1 + event.magnification) }
}

/// 글이 놓이는 판. 글쇠와 마우스를 받고, 한글을 짜 맞춘다.
final class TermPad: NSView {
    let session: Term.Session
    private var pane: Term.Pane { session.pane }
    private var making = ""
    private var anchor: Term.Span?
    private var isDragging = false
    /// 지금 누른 글쇠. 글자 짜 맞추기가 끝난 뒤 그 글쇠의 뜻을 마저 한다.
    private var pressed: (Term.Key, Term.Mods)?

    init(_ session: Term.Session) {
        self.session = session
        super.init(frame: .zero)
        wantsLayer = true
        layer?.addSublayer(pane.root)
        registerForDraggedTypes([.fileURL])
        setAccessibilityElement(true)
        setAccessibilityRole(.textArea)
        setAccessibilityLabel(say("터미널"))
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func accessibilityValue() -> Any? { session.spoken }

    override func becomeFirstResponder() -> Bool {
        session.focus(true)
        return true
    }

    override func resignFirstResponder() -> Bool {
        unmarkText()
        session.focus(false)
        return true
    }

    override func viewDidMoveToWindow() {
        // 열자마자 칠 수 있게. 있던 터미널을 다시 볼 때는 다른 칸에 쓰던 것을 빼앗지 않는다
        if let window, session.isNew || window.firstResponder === window || window.firstResponder == nil { window.makeFirstResponder(self) }
    }

    // MARK: 글쇠

    private static let special: [Int: Term.Key] = [
        NSUpArrowFunctionKey: .up, NSDownArrowFunctionKey: .down, NSLeftArrowFunctionKey: .left, NSRightArrowFunctionKey: .right,
        NSHomeFunctionKey: .home, NSEndFunctionKey: .end, NSPageUpFunctionKey: .pageUp, NSPageDownFunctionKey: .pageDown,
        NSInsertFunctionKey: .insert, NSDeleteFunctionKey: .delete, 0x0D: .enter, 0x03: .enter, 0x09: .tab, 0x19: .tab, 0x7F: .backspace, 0x1B: .escape,
    ]

    private static func key(_ event: NSEvent) -> Term.Key? {
        guard let code = event.charactersIgnoringModifiers?.unicodeScalars.first.map({ Int($0.value) }) else { return nil }
        if (NSF1FunctionKey...NSF12FunctionKey).contains(code) { return .function(code - NSF1FunctionKey + 1) }
        return special[code]
    }

    private static func mods(_ event: NSEvent) -> Term.Mods {
        let flags = event.modifierFlags
        return [flags.contains(.shift) ? .shift : [], flags.contains(.option) ? .option : [], flags.contains(.control) ? .control : []]
    }

    override func keyDown(with event: NSEvent) {
        guard !event.modifierFlags.contains(.command) else { return super.keyDown(with: event) }
        NSCursor.setHiddenUntilMouseMoves(true)
        let (key, mods) = (Self.key(event), Self.mods(event))
        if hasMarkedText() {
            pressed = key.map { ($0, mods) }
            interpretKeyEvents([event])
            pressed = nil
        } else if let key {
            session.press(key, mods)
        } else if mods.contains(.control), let letter = event.charactersIgnoringModifiers?.first, let words = Term.control(Term.latin(letter)) {
            session.type(words)
        } else {
            interpretKeyEvents([event])
        }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let isMine = window?.firstResponder === self && event.modifierFlags.intersection([.command, .shift, .option, .control]) == .command
        guard isMine, event.charactersIgnoringModifiers.map({ Term.latin($0.first ?? " ") }) == "f" else { return super.performKeyEquivalent(with: event) }
        session.finding = session.finding ?? ""
        return true
    }

    @objc func copy(_ sender: Any?) { session.copy() }
    @objc func paste(_ sender: Any?) { if let words = NSPasteboard.general.string(forType: .string) { session.paste(words) } }
    override func selectAll(_ sender: Any?) { session.chooseAll() }
    @objc private func find(_ sender: Any?) { session.finding = session.finding ?? "" }

    // MARK: 마우스

    private func point(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }

    override func mouseDown(with event: NSEvent) {
        window?.makeFirstResponder(self)
        let point = point(event)
        isDragging = false
        if !event.modifierFlags.contains(.shift), session.mouse(.press(0), at: point, Self.mods(event)) { return anchor = nil }
        let spot = pane.spot(at: point)
        anchor = Term.Span(from: spot, to: spot)
        pane.chosen = nil
        guard event.clickCount > 1 else { return }
        isDragging = true
        Task {
            anchor = event.clickCount == 2 ? await pane.console.word(at: spot) : await pane.console.paragraph(at: spot.line)
            pane.chosen = anchor
        }
    }

    override func mouseDragged(with event: NSEvent) {
        let point = point(event)
        guard let anchor else { return void(session.mouse(.drag(0), at: point, Self.mods(event))) }
        isDragging = true
        autoscroll(with: event)
        // 글자의 가운데를 넘어야 고른다
        var spot = pane.spot(at: CGPoint(x: point.x + pane.measure.width / 2, y: point.y))
        if point.x > pane.point(spot.line, pane.frame.columns).x - pane.measure.width / 2 { spot.x = pane.frame.columns }
        pane.chosen = Term.Span(from: min(anchor.from, spot), to: max(anchor.to, spot))
    }

    override func mouseUp(with event: NSEvent) {
        let point = point(event)
        guard anchor != nil else { return void(session.mouse(.release(0), at: point, Self.mods(event))) }
        guard !isDragging else { return }
        Task { if let link = await pane.console.link(at: pane.spot(at: point)), pane.rect(link.span.from.line, 0..<pane.frame.columns).minX <= point.x { session.openURL(link.url) } }
    }

    private func void(_ done: Bool) {}

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        for area in trackingAreas { removeTrackingArea(area) }
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self))
    }

    override func mouseMoved(with event: NSEvent) {
        let point = point(event)
        if session.mouse(.move, at: point) { return }
        Task {
            let link = await pane.console.link(at: pane.spot(at: point))
            pane.hovered = link?.span
            (link == nil ? NSCursor.iBeam : .pointingHand).set()
        }
    }

    override func mouseEntered(with event: NSEvent) { NSCursor.iBeam.set() }

    override func mouseExited(with event: NSEvent) {
        pane.hovered = nil
        NSCursor.arrow.set()
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        window?.makeFirstResponder(self)
        let menu = NSMenu()
        menu.autoenablesItems = false
        func add(_ title: String, _ action: Selector, _ on: Bool = true) {
            let item = menu.addItem(withTitle: title, action: action, keyEquivalent: "")
            (item.target, item.isEnabled) = (self, on)
        }
        add(say("복사"), #selector(copy(_:)), pane.chosen?.isEmpty == false)
        add(say("붙여 넣기"), #selector(paste(_:)), !session.isOver)
        add(say("모두 고르기"), #selector(selectAll(_:)))
        menu.addItem(.separator())
        add(say("찾기"), #selector(find(_:)))
        return menu
    }

    // MARK: 놓은 파일은 길로

    override func draggingEntered(_ sender: any NSDraggingInfo) -> NSDragOperation { session.isOver ? [] : .copy }

    override func performDragOperation(_ sender: any NSDraggingInfo) -> Bool {
        let urls = sender.draggingPasteboard.readObjects(forClasses: [NSURL.self]) as? [URL] ?? []
        guard !urls.isEmpty else { return false }
        session.type(urls.map { "'" + $0.path.replacingOccurrences(of: "'", with: "'\\''") + "' " }.joined())
        return true
    }
}

// MARK: - 한글 짜 맞추기

extension TermPad: @preconcurrency NSTextInputClient {
    private func plain(_ string: Any) -> String { (string as? NSAttributedString)?.string ?? string as? String ?? "" }

    func insertText(_ string: Any, replacementRange: NSRange) {
        making = ""
        pane.make("")
        let words = plain(string)
        if !words.unicodeScalars.contains(where: { (0xF700...0xF8FF).contains($0.value) }) { session.type(words) }
    }

    func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        making = plain(string)
        session.toEnd()
        pane.make(making)
    }

    /// 짜 맞추던 글자는 버리지 않고 보낸다.
    func unmarkText() {
        guard !making.isEmpty else { return }
        let words = making
        making = ""
        pane.make("")
        session.type(words)
        inputContext?.discardMarkedText()
    }

    override func doCommand(by selector: Selector) { if let (key, mods) = pressed { session.press(key, mods) } }

    func hasMarkedText() -> Bool { !making.isEmpty }
    func markedRange() -> NSRange { making.isEmpty ? NSRange(location: NSNotFound, length: 0) : NSRange(location: 0, length: making.utf16.count) }
    func selectedRange() -> NSRange { NSRange(location: making.utf16.count, length: 0) }
    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    func characterIndex(for point: NSPoint) -> Int { 0 }
    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        window?.convertToScreen(convert(pane.cursorRect, to: nil)) ?? .zero
    }
}
#endif
