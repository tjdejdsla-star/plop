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
        let acts = context.environment.errands
        view.open = { acts.open($0) }
        view.inside.show(part.blocks, with: ProseText(setting: setting, palette: context.environment.palette, acts: acts))
        view.inside.mark(hits, current: current)
        view.reveal(context.environment.finder)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: ProseView, context: Context) -> CGSize? {
        let width = min(max(proposal.width ?? setting.look.width, 40), 4_000)
        return CGSize(width: width, height: uiView.inside.height(width))
    }
}

/// 코드와 출력을 담는 글 상자. `wide` 는 가장 긴 줄의 폭이고, 없으면 놓인 폭에서 줄을 바꾼다.
struct MonoBox: UIViewRepresentable {
    let text: Weave
    let wide: CGFloat?

    func makeUIView(context: Context) -> ProseView { ProseView(ProseBody()) }

    func updateUIView(_ view: ProseView, context: Context) {
        view.inside.show(text, context.environment.setting, context.environment.palette)
        view.reveal(context.environment.finder)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: ProseView, context: Context) -> CGSize? {
        let width = wide ?? min(max(proposal.width ?? 360, 40), 4_000)
        return CGSize(width: width, height: uiView.inside.height(width))
    }
}

final class ProseView: UITextView, UITextViewDelegate {
    let inside: ProseBody
    var open: (URL) -> Void = { _ in }
    private var calling: Finder?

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
        // 굴리지 않는 글 상자는 글이 놓일 높이까지 제 높이로 묶는다. 그러면 늘어난 줄이 앉지 못하고 사라진다
        inside.container.heightTracksTextView = false
        linkTextAttributes = [:]
        delegate = self
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("스토리보드에서 쓰지 않는다") }

    /// 찾기가 이 상자로 옮겨 왔으면 그 글까지 굴린다. 재 보려고 만들었다 버리는 상자도 있어, 창에 놓인 뒤에 한다.
    func reveal(_ finder: Finder?) {
        calling = finder?.calls(inside.spot != nil)
        if calling != nil { setNeedsLayout() }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 1 else { return }
        inside.lay(bounds.width)
        if let spot = inside.spot, window != nil, calling?.claim() == true { Task { unroll(to: inside.place(spot)) } }
    }

    func textView(_ textView: UITextView, primaryActionFor item: UITextItem, defaultAction: UIAction) -> UIAction? {
        guard case .link(let url) = item.content else { return defaultAction }
        return UIAction { [open] _ in open(url) }
    }

    override func copy(_ sender: Any?) {
        UIPasteboard.general.string = inside.plain(selectedRange)
    }
}

/// 글 상자가 아닌 곳(표, 단계)에서 지금 보는 찾은 글. 보이지 않는 표지를 그 자리에 깔고, 찾기가 옮겨 오면 거기까지 굴린다.
struct Beacon: UIViewRepresentable {
    func makeUIView(context: Context) -> BeaconView { BeaconView() }

    func updateUIView(_ view: BeaconView, context: Context) {
        view.calling = context.environment.finder?.calls(true)
    }
}

final class BeaconView: UIView {
    var calling: Finder? { didSet { setNeedsLayout() } }

    override func layoutSubviews() {
        super.layoutSubviews()
        if window != nil, !bounds.isEmpty, calling?.claim() == true { Task { unroll(to: bounds) } }
    }
}

extension UIView {
    /// 이 자리가 보이게 바깥의 굴리는 칸들을 안쪽부터 굴린다. 코드는 옆으로 굴리는 칸 안에 있고, 그 바깥에 긴 글이 또 있다.
    fileprivate func unroll(to spot: CGRect) {
        let scrolls = sequence(first: self, next: \.superview).compactMap { $0 as? UIScrollView }.filter { $0 !== self }
        let isCalm = UIAccessibility.isReduceMotionEnabled || !UIView.areAnimationsEnabled
        for scroll in scrolls {
            // 안쪽이 천천히 굴러가는 동안에는 바깥에서 본 자리를 알 수 없어, 맨 바깥만 천천히 굴린다
            scroll.scrollRectToVisible(convert(spot, to: scroll).insetBy(dx: -24, dy: -100), animated: !isCalm && scroll === scrolls.last)
        }
    }
}
#endif
