#if os(macOS)
import AppKit
import SwiftUI

/// 여러 문단을 한 번에 고를 수 있는 글 상자(Mac).
struct ProseBox: NSViewRepresentable {
    let part: Part
    let setting: Setting
    let hits: [Finder.Hit]
    let current: Finder.Hit?

    func makeNSView(context: Context) -> ProseView { ProseView(ProseBody()) }

    func updateNSView(_ view: ProseView, context: Context) {
        let acts = context.environment.errands
        view.open = { acts.open($0) }
        if view.inside.show(part.blocks, with: ProseText(setting: setting, palette: context.environment.palette, acts: acts)) { view.redraw() }
        view.inside.mark(hits, current: current)
        view.reveal(context.environment.finder)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: ProseView, context: Context) -> CGSize? {
        let width = min(max(proposal.width ?? setting.look.width, 40), 4_000)
        return CGSize(width: width, height: nsView.inside.height(width))
    }
}

/// 코드와 출력을 담는 글 상자. `wide` 는 가장 긴 줄의 폭이고, 없으면 놓인 폭에서 줄을 바꾼다.
struct MonoBox: NSViewRepresentable {
    let text: Weave
    let wide: CGFloat?

    func makeNSView(context: Context) -> ProseView { ProseView(ProseBody()) }

    func updateNSView(_ view: ProseView, context: Context) {
        if view.inside.show(text, context.environment.setting, context.environment.palette) { view.redraw() }
        view.reveal(context.environment.finder)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: ProseView, context: Context) -> CGSize? {
        let width = wide ?? min(max(proposal.width ?? 600, 40), 4_000)
        return CGSize(width: width, height: nsView.inside.height(width))
    }
}

final class ProseView: NSTextView {
    let inside: ProseBody
    var open: (URL) -> Void = { _ in }
    private var calling: Finder?

    init(_ inside: ProseBody) {
        self.inside = inside
        super.init(frame: .zero, textContainer: inside.container)
        isEditable = false
        isSelectable = true
        isRichText = true
        drawsBackground = false
        textContainerInset = .zero
        isVerticallyResizable = false
        isHorizontallyResizable = false
        inside.container.widthTracksTextView = false
        linkTextAttributes = [.cursor: NSCursor.pointingHand]
        isAutomaticLinkDetectionEnabled = false
        setContentHuggingPriority(.required, for: .vertical)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("스토리보드에서 쓰지 않는다") }

    /// 여기서 줄을 앉히면 폭이 정해진 뒤 한 번 더 앉히게 된다. 굴릴 때 가장 큰 짐이었다.
    func redraw() { setNeedsDisplay(bounds, avoidAdditionalLayout: true) }

    /// 찾기가 이 상자로 옮겨 왔으면 그 글까지 굴린다. 재 보려고 만들었다 버리는 상자도 있어, 창에 놓인 뒤에 한다.
    func reveal(_ finder: Finder?) {
        calling = finder?.calls(inside.spot != nil)
        if calling != nil { needsLayout = true }
    }

    override func layout() {
        super.layout()
        guard bounds.width > 1 else { return }
        inside.lay(bounds.width)
        if let spot = inside.spot, window != nil, calling?.claim() == true { Task { unroll(to: inside.place(spot)) } }
    }

    override func clicked(onLink link: Any, at index: Int) {
        if let url = link as? URL { open(url) }
    }

    // MARK: 복사

    override var writablePasteboardTypes: [NSPasteboard.PasteboardType] { [.string] }

    override func writeSelection(to board: NSPasteboard, type: NSPasteboard.PasteboardType) -> Bool {
        guard type == .string else { return false }
        return board.setString(inside.plain(selectedRange()), forType: .string)
    }

    /// 다른 곳을 누르면 고른 표시를 거둔다. 글 상자마다 남아 있으면 무엇을 골랐는지 알 수 없다.
    override func resignFirstResponder() -> Bool {
        setSelectedRange(NSRange(location: 0, length: 0))
        return super.resignFirstResponder()
    }
}

/// 글 상자가 아닌 곳(표, 단계)에서 지금 보는 찾은 글. 보이지 않는 표지를 그 자리에 깔고, 찾기가 옮겨 오면 거기까지 굴린다.
struct Beacon: NSViewRepresentable {
    func makeNSView(context: Context) -> BeaconView { BeaconView() }

    func updateNSView(_ view: BeaconView, context: Context) {
        view.calling = context.environment.finder?.calls(true)
    }
}

final class BeaconView: NSView {
    var calling: Finder? { didSet { needsLayout = true } }

    override func layout() {
        super.layout()
        if window != nil, !bounds.isEmpty, calling?.claim() == true { Task { unroll(to: bounds) } }
    }
}

extension NSView {
    /// 이 자리가 보이게 바깥의 굴리는 칸들을 안쪽부터 굴린다. 코드는 옆으로 굴리는 칸 안에 있고, 그 바깥에 긴 글이 또 있다.
    fileprivate func unroll(to spot: CGRect) {
        var view = self
        while let scroll = view.enclosingScrollView, let page = scroll.documentView {
            page.scrollToVisible(convert(spot, to: page).insetBy(dx: -24, dy: -100))
            view = scroll
        }
    }
}
#endif
