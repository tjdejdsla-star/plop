#if os(iOS)
import SwiftUI
import UIKit

/// 여러 문단을 한 번에 고를 수 있는 글 상자(아이폰).
struct ProseBox: UIViewRepresentable {
    let part: Part
    let setting: Setting
    let hits: [Finder.Hit]
    let current: Finder.Hit?

    func makeUIView(context: Context) -> ProseView { ProseView(ProseBody()) }

    func updateUIView(_ view: ProseView, context: Context) {
        let acts = context.environment.textActs
        view.open = acts.open
        view.inside.show(part.blocks, with: ProseText(setting: setting, palette: Palette(setting.look, in: context.environment), acts: acts))
        if let spot = view.inside.mark(hits, current: current) { view.reveal(spot) }
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: ProseView, context: Context) -> CGSize? {
        let width = min(max(proposal.width ?? setting.look.width, 40), 4_000)
        return CGSize(width: width, height: uiView.inside.height(width))
    }
}

final class ProseView: UITextView, UITextViewDelegate {
    let inside: ProseBody
    var open: (URL) -> Void = { _ in }

    init(_ inside: ProseBody) {
        self.inside = inside
        super.init(frame: .zero, textContainer: inside.container)
        isEditable = false
        isSelectable = true
        isScrollEnabled = false
        backgroundColor = .clear
        textContainerInset = .zero
        contentInsetAdjustmentBehavior = .never
        inside.container.widthTracksTextView = false
        linkTextAttributes = [:]
        delegate = self
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("스토리보드에서 쓰지 않는다") }

    /// 찾은 자리가 화면 밖이면 거기까지 굴린다. 자리가 다 놓인 다음 차례에 한다.
    func reveal(_ spot: CGRect) {
        Task {
            var up = superview
            while let view = up, !(view is UIScrollView) { up = view.superview }
            guard let scroll = up as? UIScrollView else { return }
            scroll.scrollRectToVisible(convert(spot, to: scroll).insetBy(dx: 0, dy: -100), animated: true)
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if bounds.width > 1 { inside.lay(bounds.width) }
    }

    func textView(_ textView: UITextView, primaryActionFor item: UITextItem, defaultAction: UIAction) -> UIAction? {
        guard case .link(let url) = item.content else { return defaultAction }
        return UIAction { [open] _ in open(url) }
    }

    override func copy(_ sender: Any?) {
        UIPasteboard.general.string = inside.plain(selectedRange)
    }
}
#endif
