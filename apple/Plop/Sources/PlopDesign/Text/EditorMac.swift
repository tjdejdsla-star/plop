#if os(macOS)
import SwiftUI
import UniformTypeIdentifiers

struct EditorBox: NSViewRepresentable {
    @Binding var text: String
    let setup: EditorSetup

    func makeCoordinator() -> EditorDriver { EditorDriver(text: $text, setup: setup) }

    func makeNSView(context: Context) -> NSScrollView {
        let view = EditorView(usingTextLayoutManager: true)
        view.dress(setup)
        view.string = text
        view.delegate = context.coordinator
        view.driver = context.coordinator
        context.coordinator.echo.told(text)
        let scroll = NSScrollView()
        scroll.documentView = view
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.verticalScrollElasticity = .none
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let view = scroll.documentView as? EditorView else { return }
        let driver = context.coordinator
        driver.text = $text
        driver.setup = setup
        view.dress(setup)
        if driver.echo.isNew(text) { view.replaceAll(text) }
        driver.settleFocus(view)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView scroll: NSScrollView, context: Context) -> CGSize? {
        guard let view = scroll.documentView as? EditorView, let width = proposal.width, width.isFinite, width > 0 else { return nil }
        if setup.fills, let height = proposal.height, height.isFinite { return CGSize(width: width, height: height) }
        return CGSize(width: width, height: setup.clamp(view.textHeight(width: width, limit: setup.height(setup.lines.upperBound))))
    }
}

final class EditorDriver: NSObject, NSTextViewDelegate {
    var text: Binding<String>
    var setup: EditorSetup
    var echo = EditorEcho()

    init(text: Binding<String>, setup: EditorSetup) {
        self.text = text
        self.setup = setup
    }

    func textDidChange(_ note: Notification) {
        if let view = note.object as? EditorView { tell(view) }
    }

    func tell(_ view: EditorView) {
        let now = view.string
        guard now != text.wrappedValue else { return }
        echo.told(now)
        text.wrappedValue = now
        view.enclosingScrollView?.invalidateIntrinsicContentSize()
    }

    func textView(_ view: NSTextView, doCommandBy command: Selector) -> Bool {
        switch command {
        case #selector(NSResponder.insertNewline(_:)):
            if setup.keys?(.enter) == true { return true }
            guard let send = setup.send else { return false }
            if NSApp.currentEvent?.modifierFlags.contains(.shift) == true {
                view.insertNewlineIgnoringFieldEditor(nil)
            } else {
                send()
            }
            return true
        case #selector(NSResponder.moveUp(_:)): return setup.keys?(.up) ?? false
        case #selector(NSResponder.moveDown(_:)): return setup.keys?(.down) ?? false
        case #selector(NSResponder.cancelOperation(_:)): return setup.keys?(.escape) ?? false
        case #selector(NSResponder.insertTab(_:)):
            if setup.keys?(.tab) != true { view.window?.selectNextKeyView(nil) }
            return true
        case #selector(NSResponder.insertBacktab(_:)):
            view.window?.selectPreviousKeyView(nil)
            return true
        default: return false
        }
    }

    /// 바깥에서 정한 초점으로 옮긴다. 화면을 그리는 도중이라 다음 차례로 미룬다.
    func settleFocus(_ view: EditorView) {
        guard let focus = setup.focus, let window = view.window, setup.wants != (window.firstResponder === view) else { return }
        Task { @MainActor in
            // 그 사이 사람이 칸을 눌렀을 수 있어 지금 값을 다시 읽는다
            let wants = focus.wrappedValue
            guard (window.firstResponder === view) != wants else { return }
            window.makeFirstResponder(wants ? view : nil)
        }
    }

    func focusMoved(_ on: Bool) {
        guard let focus = setup.focus, focus.wrappedValue != on else { return }
        Task { @MainActor in if focus.wrappedValue != on { focus.wrappedValue = on } }
    }
}

final class EditorView: NSTextView {
    weak var driver: EditorDriver?
    private var dressed: (size: CGFloat, enabled: Bool)?

    func dress(_ setup: EditorSetup) {
        let size = setup.size
        guard dressed?.size != size || dressed?.enabled != setup.enabled else { return }
        dressed = (size, setup.enabled)
        drawsBackground = false
        isRichText = false
        importsGraphics = false
        allowsUndo = true
        textContainerInset = .zero
        textContainer?.lineFragmentPadding = 0
        textContainer?.widthTracksTextView = true
        isVerticallyResizable = true
        isHorizontallyResizable = false
        autoresizingMask = [.width]
        maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        isAutomaticQuoteSubstitutionEnabled = false
        isAutomaticDashSubstitutionEnabled = false
        isAutomaticSpellingCorrectionEnabled = false
        isContinuousSpellCheckingEnabled = false
        insertionPointColor = Shade.strong
        selectedTextAttributes = [.backgroundColor: Shade.selection]
        isEditable = setup.enabled
        font = setup.font
        textColor = Shade.strong
        typingAttributes = setup.look
        defaultParagraphStyle = setup.look[.paragraphStyle] as? NSParagraphStyle
        if let storage = textStorage, storage.length > 0 {
            storage.setAttributes(setup.look, range: NSRange(location: 0, length: storage.length))
        }
        setAccessibilityPlaceholderValue(setup.hint)
    }

    /// 바깥에서 글을 바꿨을 때. 조합하던 글자는 버리고 커서를 끝으로 보낸다.
    func replaceAll(_ text: String) {
        if hasMarkedText() {
            inputContext?.discardMarkedText()
            unmarkText()
        }
        string = text
        if let setup = driver?.setup, let storage = textStorage {
            typingAttributes = setup.look
            storage.setAttributes(setup.look, range: NSRange(location: 0, length: storage.length))
        }
        setSelectedRange(NSRange(location: (text as NSString).length, length: 0))
        undoManager?.removeAllActions(withTarget: textStorage ?? self)
        enclosingScrollView?.invalidateIntrinsicContentSize()
    }

    func textHeight(width: CGFloat, limit: CGFloat) -> CGFloat {
        guard let manager = textLayoutManager, let container = textContainer else { return 0 }
        if abs(container.size.width - width) > 0.5 { container.size = CGSize(width: width, height: 0) }
        return manager.height(upTo: limit)
    }

    /// 조합하는 글자는 textDidChange 로 오지 않는다. 자리 글이 겹쳐 보이지 않게 여기서 알린다.
    override func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        super.setMarkedText(string, selectedRange: selectedRange, replacementRange: replacementRange)
        driver?.tell(self)
    }

    /// 창에 붙기 전에 정해 둔 초점은 붙은 뒤에야 옮길 수 있다.
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        driver?.settleFocus(self)
    }

    override func becomeFirstResponder() -> Bool {
        let done = super.becomeFirstResponder()
        if done { driver?.focusMoved(true) }
        return done
    }

    override func resignFirstResponder() -> Bool {
        let done = super.resignFirstResponder()
        if done { driver?.focusMoved(false) }
        return done
    }

    /// 파일을 끌어다 놓는 것은 바깥 작성칸이 받는다. 여기서 받으면 경로가 글로 들어간다.
    override var acceptableDragTypes: [NSPasteboard.PasteboardType] { [.string] }

    override func paste(_ sender: Any?) {
        if !take(from: .general) { pasteAsPlainText(sender) }
    }

    /// 그림이나 파일이면 바깥에 넘기고 참.
    func take(from board: NSPasteboard) -> Bool {
        guard let paste = driver?.setup.paste else { return false }
        let found = Self.pasted(from: board)
        if !found.isEmpty { paste(found) }
        return !found.isEmpty
    }

    /// 파일이 먼저, 글이 없을 때만 그림. 글과 그림이 함께 온 것은 글로 본다.
    private static func pasted(from board: NSPasteboard) -> [Pasted] {
        let options: [NSPasteboard.ReadingOptionKey: Any] = [.urlReadingFileURLsOnly: true]
        let files = board.readObjects(forClasses: [NSURL.self], options: options) as? [URL] ?? []
        if !files.isEmpty { return files.map(Pasted.file) }
        guard board.string(forType: .string) == nil else { return [] }
        if let png = board.data(forType: .png) { return [.image(png, .png)] }
        guard let tiff = board.data(forType: .tiff), let bitmap = NSBitmapImageRep(data: tiff),
              let png = bitmap.representation(using: .png, properties: [:]) else { return [] }
        return [.image(png, .png)]
    }
}
#endif
