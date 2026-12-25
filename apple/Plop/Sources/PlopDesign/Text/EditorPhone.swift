#if os(iOS)
import SwiftUI
import UniformTypeIdentifiers

struct EditorBox: UIViewRepresentable {
    @Binding var text: String
    let setup: EditorSetup

    func makeCoordinator() -> EditorDriver { EditorDriver(text: $text, setup: setup) }

    func makeUIView(context: Context) -> EditorView {
        let view = EditorView(usingTextLayoutManager: true)
        view.driver = context.coordinator
        view.dress(setup)
        view.text = text
        view.delegate = context.coordinator
        context.coordinator.echo.told(text)
        return view
    }

    func updateUIView(_ view: EditorView, context: Context) {
        let driver = context.coordinator
        driver.text = $text
        driver.setup = setup
        view.dress(setup)
        if driver.echo.isNew(text) { view.replaceAll(text) }
        driver.settleFocus(view)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView view: EditorView, context: Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite, width > 0 else { return nil }
        if setup.fills, let height = proposal.height, height.isFinite { return CGSize(width: width, height: height) }
        let limit = setup.height(setup.lines.upperBound)
        return CGSize(width: width, height: setup.clamp(view.textHeight(width: width, limit: limit)))
    }
}

final class EditorDriver: NSObject, UITextViewDelegate {
    var text: Binding<String>
    var setup: EditorSetup
    var echo = EditorEcho()

    init(text: Binding<String>, setup: EditorSetup) {
        self.text = text
        self.setup = setup
    }

    func textViewDidChange(_ view: UITextView) {
        echo.told(view.text)
        text.wrappedValue = view.text
        view.invalidateIntrinsicContentSize()
    }

    func textViewDidBeginEditing(_ view: UITextView) { focusMoved(true) }
    func textViewDidEndEditing(_ view: UITextView) {
        // 칸이 한 줄로 접히면 첫 줄이 보이게
        view.setContentOffset(.zero, animated: false)
        focusMoved(false)
    }

    /// 바깥에서 정한 초점으로 옮긴다. 화면을 그리는 도중이라 다음 차례로 미룬다.
    func settleFocus(_ view: EditorView) {
        guard let focus = setup.focus, view.window != nil, setup.wants != view.isFirstResponder else { return }
        Task { @MainActor in
            // 그 사이 사람이 칸을 눌렀을 수 있어 지금 값을 다시 읽는다
            let wants = focus.wrappedValue
            guard view.isFirstResponder != wants else { return }
            guard wants else {
                view.resignFirstResponder()
                return
            }
            // 화면이 밀려 드나드는 사이에 글자판을 올리면 SwiftUI 가 그 높이를 놓쳐 쓰는 칸이 글자판 뒤에 남는다
            if view.slide?.animate(alongsideTransition: nil, completion: { [weak self] _ in self?.settleFocus(view) }) == true { return }
            view.becomeFirstResponder()
        }
    }

    private func focusMoved(_ on: Bool) {
        guard let focus = setup.focus, focus.wrappedValue != on else { return }
        Task { @MainActor in if focus.wrappedValue != on { focus.wrappedValue = on } }
    }
}

final class EditorView: UITextView {
    weak var driver: EditorDriver?
    private var dressed: (size: CGFloat, enabled: Bool)?

    func dress(_ setup: EditorSetup) {
        accessibilityLabel = setup.hint
        let size = setup.size
        guard dressed?.size != size || dressed?.enabled != setup.enabled else { return }
        dressed = (size, setup.enabled)
        backgroundColor = .clear
        textContainerInset = .zero
        textContainer.lineFragmentPadding = 0
        showsHorizontalScrollIndicator = false
        alwaysBounceVertical = false
        contentInsetAdjustmentBehavior = .never
        smartQuotesType = .no
        smartDashesType = .no
        tintColor = Shade.strong
        isEditable = setup.enabled
        font = setup.font
        textColor = Shade.strong
        typingAttributes = setup.look
        if textStorage.length > 0 {
            textStorage.setAttributes(setup.look, range: NSRange(location: 0, length: textStorage.length))
        }
    }

    /// 화면에 붙기 전에 정해 둔 초점은 붙은 뒤에야 옮길 수 있다.
    override func didMoveToWindow() {
        super.didMoveToWindow()
        driver?.settleFocus(self)
    }

    /// 이 칸이 든 화면이 지금 밀려 드나드는 중이면 그 움직임.
    var slide: UIViewControllerTransitionCoordinator? {
        sequence(first: self as UIResponder, next: \.next).lazy.compactMap { $0 as? UIViewController }.first?.transitionCoordinator
    }

    /// 바깥에서 글을 바꿨을 때. 조합하던 글자는 버리고 커서를 끝으로 보낸다.
    func replaceAll(_ text: String) {
        if markedTextRange != nil { unmarkText() }
        self.text = text
        if let look = driver?.setup.look {
            textStorage.setAttributes(look, range: NSRange(location: 0, length: textStorage.length))
            typingAttributes = look
        }
        invalidateIntrinsicContentSize()
    }

    func textHeight(width: CGFloat, limit: CGFloat) -> CGFloat {
        guard let manager = textLayoutManager else { return 0 }
        if abs(textContainer.size.width - width) > 0.5 { textContainer.size = CGSize(width: width, height: 0) }
        return manager.height(upTo: limit)
    }

    /// 글자판을 붙여 쓸 때는 command 와 돌아옴으로 보낸다.
    override var keyCommands: [UIKeyCommand]? {
        guard driver?.setup.send != nil else { return nil }
        return [UIKeyCommand(input: "\r", modifierFlags: .command, action: #selector(send))]
    }

    @objc private func send() { driver?.setup.send?() }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(paste(_:)), driver?.setup.paste != nil, UIPasteboard.general.hasImages { return true }
        return super.canPerformAction(action, withSender: sender)
    }

    override func paste(_ sender: Any?) {
        guard let take = driver?.setup.paste, !UIPasteboard.general.hasStrings else { return super.paste(sender) }
        let found = UIPasteboard.general.itemProviders.filter { $0.hasItemConformingToTypeIdentifier(UTType.image.identifier) }
        guard !found.isEmpty else { return super.paste(sender) }
        Task {
            var items: [Pasted] = []
            for provider in found { if let item = await Self.image(from: provider) { items.append(item) } }
            if !items.isEmpty { take(items) }
        }
    }

    private static func image(from provider: NSItemProvider) async -> Pasted? {
        let kind = provider.registeredContentTypes.first { $0.conforms(to: .image) } ?? .png
        return await withCheckedContinuation { done in
            _ = provider.loadDataRepresentation(for: kind) { data, _ in
                done.resume(returning: data.map { .image($0, kind) })
            }
        }
    }
}
#endif
