#if os(iOS)
import UIKit

/// 글자판이 친 것을 받는 쪽: 터미널과, 폰에서 보는 Mac 화면.
protocol Typist: AnyObject {
    /// 다음 글자 하나는 짜 맞추지 말고 그대로 달라(눌러 둔 꾸밈 글쇠가 있을 때).
    var wantsRaw: Bool { get }
    func focus(_ isOn: Bool)
    func type(_ words: String)
    func press(_ key: Term.Key, _ mods: Term.Mods)
    func paste(_ words: String)
    /// 아직 다 짜 맞추지 않은 글자. 화면에 보이기만 한다.
    func make(_ words: String)
}

extension Term.Session: Typist {
    var wantsRaw: Bool { control }
    func make(_ words: String) { pane.make(words) }
}

/// 글자판과 말하는 자리. 보이지 않는 시스템의 글 상자에 치게 두어야 한글, 받아쓰기, 다른 나라 글자가 제대로 짜 맞춰진다.
final class TermInput: UITextView, UITextViewDelegate {
    private let typist: any Typist
    private var typing = Term.Typing()

    init(_ typist: any Typist) {
        self.typist = typist
        super.init(frame: .zero, textContainer: nil)
        delegate = self
        alpha = 0.02
        isScrollEnabled = false
        isAccessibilityElement = false
        autocorrectionType = .no
        autocapitalizationType = .none
        spellCheckingType = .no
        smartQuotesType = .no
        smartDashesType = .no
        smartInsertDeleteType = .no
        inlinePredictionType = .no
        keyboardType = .default
        tintColor = .clear
        text = typing.text
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    /// 누르는 것은 아래의 글 상자가 받는다.
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool { false }

    override func becomeFirstResponder() -> Bool {
        let done = super.becomeFirstResponder()
        if done { typist.focus(true) }
        return done
    }

    override func resignFirstResponder() -> Bool {
        settle(typing.finish())
        let done = super.resignFirstResponder()
        if done { typist.focus(false) }
        return done
    }

    func textViewDidChange(_ view: UITextView) {
        if markedTextRange != nil { typist.make(markedText) } else { settle(typing.take(text)) }
    }

    private var markedText: String { markedTextRange.flatMap { text(in: $0) } ?? "" }

    private func settle(_ words: String) {
        if !words.isEmpty { typist.type(words) }
        typist.make(typing.making)
        if typing.text != text {
            text = typing.text
            selectedRange = NSRange(location: (text as NSString).length, length: 0)
        }
    }

    override func deleteBackward() {
        guard typing.making.isEmpty, markedTextRange == nil else { return super.deleteBackward() }
        typist.press(.backspace, [])
        settle(typing.finish())
    }

    /// 눌러 둔 Control 과 줄 바꿈은 짜 맞추지 않고 바로 간다.
    func textView(_ view: UITextView, shouldChangeTextIn range: NSRange, replacementText words: String) -> Bool {
        guard words == "\n" || typist.wantsRaw && !words.isEmpty else { return true }
        settle(typing.finish())
        if words == "\n" { typist.press(.enter, []) } else { typist.type(words) }
        return false
    }

    override func paste(_ sender: Any?) { typist.paste(UIPasteboard.general.string ?? "") }

    // MARK: 이어 둔 글쇠판

    private static let special: [UIKeyboardHIDUsage: Term.Key] = [
        .keyboardUpArrow: .up, .keyboardDownArrow: .down, .keyboardLeftArrow: .left, .keyboardRightArrow: .right, .keyboardHome: .home, .keyboardEnd: .end,
        .keyboardPageUp: .pageUp, .keyboardPageDown: .pageDown, .keyboardDeleteForward: .delete, .keyboardEscape: .escape, .keyboardTab: .tab,
    ]

    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        for press in presses {
            guard let key = press.key, !key.modifierFlags.contains(.command) else { continue }
            let mods: Term.Mods = [
                key.modifierFlags.contains(.shift) ? .shift : [], key.modifierFlags.contains(.alternate) ? .option : [], key.modifierFlags.contains(.control) ? .control : [],
            ]
            if let special = Self.special[key.keyCode] {
                settle(typing.finish())
                return typist.press(special, mods)
            }
            if mods.contains(.control), let letter = key.charactersIgnoringModifiers.first, let words = Term.control(Term.latin(letter)) {
                settle(typing.finish())
                return typist.type(words)
            }
        }
        super.pressesBegan(presses, with: event)
    }
}
#endif
