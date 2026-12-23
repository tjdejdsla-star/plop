#if os(iOS)
import PlopDesign
import SwiftUI
import UIKit

/// 아이폰의 터미널 글 상자. 굴리기와 튕김은 시스템 것 그대로다.
struct TermGlass: UIViewRepresentable {
    let session: Term.Session
    let isDark: Bool
    let size: CGFloat

    func makeUIView(context: Context) -> TermScroll { TermScroll(session) }

    func updateUIView(_ scroll: TermScroll, context: Context) {
        scroll.session.pane.face = Term.Face(size: size, scale: scroll.traitCollection.displayScale, isDark: isDark)
        scroll.fit()
    }
}

final class TermScroll: UIScrollView, UIScrollViewDelegate, UIGestureRecognizerDelegate, UIEditMenuInteractionDelegate {
    let session: Term.Session
    private let input: TermInput
    private let knobs = [CALayer(), CALayer()]
    private lazy var menu = UIEditMenuInteraction(delegate: self)
    private var pane: Term.Pane { session.pane }
    private var follows = true
    private var isMoving = false
    private var anchor: Term.Span?
    private var turned: CGFloat = 0
    private var wheeling: UIPanGestureRecognizer?
    private var handling: UIPanGestureRecognizer?

    init(_ session: Term.Session) {
        self.session = session
        input = TermInput(session)
        super.init(frame: .zero)
        delegate = self
        alwaysBounceVertical = true
        contentInsetAdjustmentBehavior = .never
        backgroundColor = .clear
        layer.addSublayer(pane.root)
        addSubview(input)
        for knob in knobs {
            knob.bounds = CGRect(x: 0, y: 0, width: 12, height: 12)
            knob.cornerRadius = 6
            knob.zPosition = 5
            knob.isHidden = true
            knob.actions = ["position": NSNull(), "hidden": NSNull()]
            layer.addSublayer(knob)
        }
        listen()
        session.toEnd = { [weak self] in self?.goToEnd() }
        session.reveal = { [weak self] in self?.reveal($0) }
        session.setTyping = { [weak self] on in _ = on ? self?.input.becomeFirstResponder() : self?.input.resignFirstResponder() }
        pane.want = { [weak self] in self?.want ?? .tail(24) }
        pane.placed = { [weak self] in self?.place($0, $1) }
        isAccessibilityElement = true
        accessibilityLabel = say("터미널")
        accessibilityTraits = .allowsDirectInteraction
    }

    @available(*, unavailable) required init?(coder: NSCoder) { nil }

    override var accessibilityValue: String? {
        get { session.spoken }
        set {}
    }

    private func listen() {
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        let twice = UITapGestureRecognizer(target: self, action: #selector(tappedTwice))
        twice.numberOfTapsRequired = 2
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held))
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched))
        let wheel = UIPanGestureRecognizer(target: self, action: #selector(wheeled))
        let handle = UIPanGestureRecognizer(target: self, action: #selector(handled))
        (wheeling, handling) = (wheel, handle)
        for one in [tap, twice, hold, pinch, wheel, handle] {
            one.delegate = self
            addGestureRecognizer(one)
        }
        panGestureRecognizer.require(toFail: handle)
        addInteraction(menu)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        fit()
    }

    func fit() {
        session.fit(bounds.size)
        let size = CGSize(width: bounds.width, height: pane.room(in: bounds.height))
        if contentSize != size { contentSize = size }
    }

    // MARK: 굴리기

    private var last: CGFloat { max(0, contentSize.height - bounds.height) }

    private var want: Term.Want {
        let count = Int((bounds.height / pane.measure.height).rounded(.up)) + 2
        if follows { return .tail(count) }
        let first = pane.spot(at: contentOffset).line
        return .lines(max(0, first - 2)..<first + count + 1)
    }

    private func place(_ old: Term.Frame, _ new: Term.Frame) {
        isMoving = true
        defer { isMoving = false }
        fit()
        if follows || old.modes.isOther != new.modes.isOther {
            follows = true
            contentOffset.y = last
        } else if new.oldest != old.oldest {
            contentOffset.y = max(0, contentOffset.y - CGFloat(new.oldest - old.oldest) * pane.measure.height)
        }
        input.frame = pane.cursorRect
        showKnobs()
    }

    func scrollViewDidScroll(_ scroll: UIScrollView) {
        guard !isMoving else { return }
        follows = contentOffset.y >= last - pane.measure.height * 0.5
        pane.refresh()
    }

    private func goToEnd() {
        guard !follows else { return }
        follows = true
        pane.refresh()
    }

    private func reveal(_ line: Int) {
        let box = pane.rect(line, 0..<1)
        if !bounds.insetBy(dx: 0, dy: box.height).intersects(box) {
            follows = false
            contentOffset.y = min(last, max(0, box.midY - bounds.height / 2))
        }
        pane.refresh()
    }

    // MARK: 손짓

    override func gestureRecognizerShouldBegin(_ one: UIGestureRecognizer) -> Bool {
        switch one {
        case wheeling: return session.listensToWheel && knob(near: one.location(in: self)) == nil
        case handling: return knob(near: one.location(in: self)) != nil
        case panGestureRecognizer: return !session.listensToWheel && super.gestureRecognizerShouldBegin(one)
        default: return true
        }
    }

    func gestureRecognizer(_ one: UIGestureRecognizer, shouldRequireFailureOf other: UIGestureRecognizer) -> Bool { false }

    @objc private func tapped(_ tap: UITapGestureRecognizer) {
        let point = tap.location(in: self)
        if pane.chosen != nil { return choose(nil) }
        if session.mouse(.press(0), at: point) {
            session.mouse(.release(0), at: point)
            _ = input.becomeFirstResponder()
            return
        }
        Task {
            if let link = await pane.console.link(at: pane.spot(at: point)) { session.openURL(link.url) } else if !session.isOver { _ = input.becomeFirstResponder() }
        }
    }

    @objc private func tappedTwice(_ tap: UITapGestureRecognizer) { chooseWord(at: tap.location(in: self), andAsk: true) }

    private func chooseWord(at point: CGPoint, andAsk asks: Bool) {
        Task {
            let word = await pane.console.word(at: pane.spot(at: point))
            anchor = word
            choose(word)
            if asks { offer() }
        }
    }

    @objc private func held(_ hold: UILongPressGestureRecognizer) {
        let point = hold.location(in: self)
        switch hold.state {
        case .began:
            UIImpactFeedbackGenerator(style: .soft).impactOccurred(intensity: 0.45)
            chooseWord(at: point, andAsk: false)
        case .changed: drag(to: point)
        case .ended: offer()
        default: break
        }
    }

    private func drag(to point: CGPoint) {
        guard let anchor else { return }
        var spot = pane.spot(at: CGPoint(x: point.x + pane.measure.width / 2, y: point.y))
        if point.x > pane.point(spot.line, pane.frame.columns).x - pane.measure.width / 2 { spot.x = pane.frame.columns }
        choose(Term.Span(from: min(anchor.from, spot), to: max(anchor.to, spot)))
    }

    @objc private func pinched(_ pinch: UIPinchGestureRecognizer) {
        TermSize.stretch(pinch.scale)
        pinch.scale = 1
    }

    @objc private func wheeled(_ pan: UIPanGestureRecognizer) {
        if pan.state == .began { turned = 0 }
        turned -= pan.translation(in: self).y / pane.measure.height
        pan.setTranslation(.zero, in: self)
        let lines = Int(turned.rounded(.towardZero))
        turned -= CGFloat(lines)
        session.wheel(lines, at: pan.location(in: self))
    }

    // MARK: 고르기

    private func choose(_ span: Term.Span?) {
        pane.chosen = span
        showKnobs()
        if span == nil { menu.dismissMenu() }
    }

    private func showKnobs() {
        let span = pane.chosen
        for (i, knob) in knobs.enumerated() {
            knob.isHidden = span?.isEmpty != false
            guard let span else { continue }
            let (first, last) = (pane.rect(span.from.line, span.from.x..<span.from.x + 1), pane.rect(span.to.line, max(0, span.to.x - 1)..<max(1, span.to.x)))
            knob.position = i == 0 ? CGPoint(x: first.minX, y: first.minY) : CGPoint(x: last.maxX, y: last.maxY)
            knob.backgroundColor = UIColor(Tone.strong).resolvedColor(with: traitCollection).cgColor
        }
    }

    private func knob(near point: CGPoint) -> Int? {
        knobs.indices.filter { !knobs[$0].isHidden }
            .map { ($0, hypot(knobs[$0].position.x - point.x, knobs[$0].position.y - point.y)) }
            .filter { $0.1 < 28 }.min { $0.1 < $1.1 }?.0
    }

    /// 고른 자리의 끝을 끌어 넓히고 좁힌다.
    @objc private func handled(_ pan: UIPanGestureRecognizer) {
        switch pan.state {
        case .began:
            guard let span = pane.chosen, let end = knob(near: pan.location(in: self)) else { return }
            let still = end == 0 ? span.to : span.from
            anchor = Term.Span(from: still, to: still)
        case .changed: drag(to: pan.location(in: self))
        case .ended: offer()
        default: break
        }
    }

    private func offer() {
        guard let span = pane.chosen, !span.isEmpty else { return }
        menu.presentEditMenu(with: UIEditMenuConfiguration(identifier: nil, sourcePoint: pane.rect(span.from.line, span.from.x..<span.from.x + 1).origin))
    }

    func editMenuInteraction(_ menu: UIEditMenuInteraction, menuFor setup: UIEditMenuConfiguration, suggestedActions: [UIMenuElement]) -> UIMenu? {
        let session = session
        var items = [
            UIAction(title: say("복사")) { [weak self] _ in
                session.copy()
                self?.choose(nil)
            },
            UIAction(title: say("모두 고르기")) { [weak self] _ in
                session.chooseAll()
                Task { self?.showKnobs() }
            },
        ]
        if !session.isOver { items.insert(UIAction(title: say("붙여 넣기")) { _ in session.paste(UIPasteboard.general.string ?? "") }, at: 1) }
        return UIMenu(children: items)
    }

}

/// 글자판과 말하는 자리. 보이지 않는 시스템의 글 상자에 치게 두어야 한글, 받아쓰기, 다른 나라 글자가 제대로 짜 맞춰진다.
final class TermInput: UITextView, UITextViewDelegate {
    private let session: Term.Session
    private var typing = Term.Typing()

    init(_ session: Term.Session) {
        self.session = session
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
        if done { session.focus(true) }
        return done
    }

    override func resignFirstResponder() -> Bool {
        settle(typing.finish())
        let done = super.resignFirstResponder()
        if done { session.focus(false) }
        return done
    }

    func textViewDidChange(_ view: UITextView) {
        if markedTextRange != nil { session.pane.make(markedText) } else { settle(typing.take(text)) }
    }

    private var markedText: String { markedTextRange.flatMap { text(in: $0) } ?? "" }

    private func settle(_ words: String) {
        if !words.isEmpty { session.type(words) }
        session.pane.make(typing.making)
        if typing.text != text {
            text = typing.text
            selectedRange = NSRange(location: (text as NSString).length, length: 0)
        }
    }

    override func deleteBackward() {
        guard typing.making.isEmpty, markedTextRange == nil else { return super.deleteBackward() }
        session.press(.backspace)
        settle(typing.finish())
    }

    /// 눌러 둔 Control 과 줄 바꿈은 짜 맞추지 않고 바로 간다.
    func textView(_ view: UITextView, shouldChangeTextIn range: NSRange, replacementText words: String) -> Bool {
        guard words == "\n" || session.control && !words.isEmpty else { return true }
        settle(typing.finish())
        if words == "\n" { session.press(.enter) } else { session.type(words) }
        return false
    }

    override func paste(_ sender: Any?) { session.paste(UIPasteboard.general.string ?? "") }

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
                return session.press(special, mods)
            }
            if mods.contains(.control), let letter = key.charactersIgnoringModifiers.first, let words = Term.control(Term.latin(letter)) {
                settle(typing.finish())
                return session.type(words)
            }
        }
        super.pressesBegan(presses, with: event)
    }
}
#endif
