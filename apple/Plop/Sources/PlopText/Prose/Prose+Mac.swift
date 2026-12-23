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
        let acts = context.environment.textActs
        view.open = acts.open
        view.show(part.blocks, with: ProseText(setting: setting, palette: context.environment.palette, acts: acts))
        if let spot = view.inside.mark(hits, current: current) { view.reveal(spot) }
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
        if let spot = view.inside.show(text, context.environment.setting, context.environment.palette) { view.reveal(spot) }
        view.setNeedsDisplay(view.bounds, avoidAdditionalLayout: true)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: ProseView, context: Context) -> CGSize? {
        let width = wide ?? min(max(proposal.width ?? 600, 40), 4_000)
        return CGSize(width: width, height: nsView.inside.height(width))
    }
}

final class ProseView: NSTextView {
    let inside: ProseBody
    var open: (URL) -> Void = { _ in }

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

    func show(_ blocks: [Block], with text: ProseText) {
        inside.show(blocks, with: text)
        // 여기서 줄을 앉히면 폭이 정해진 뒤 한 번 더 앉힌다. 굴릴 때 가장 큰 짐이었다.
        setNeedsDisplay(bounds, avoidAdditionalLayout: true)
    }

    /// 찾은 자리가 화면 밖이면 거기까지 굴린다. 자리가 다 놓인 다음 차례에 한다.
    func reveal(_ range: NSRange) {
        Task {
            let spot = inside.place(range)
            var view: NSView = self
            // 코드는 옆으로 굴리는 칸 안에 있어, 바깥의 긴 글까지 차례로 굴린다
            while let scroll = view.enclosingScrollView, let page = scroll.documentView {
                page.scrollToVisible(convert(spot, to: page).insetBy(dx: -24, dy: -100))
                view = scroll
            }
        }
    }

    override func layout() {
        super.layout()
        if bounds.width > 1 { inside.lay(bounds.width) }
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
#endif
