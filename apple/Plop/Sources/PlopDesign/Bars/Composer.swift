import SwiftUI

/// 작성칸의 틀. 아이폰은 쉴 때 유리 한 줄이고, `open` 이면 글이 위로 올라가고 그 밑에 단추 줄이 펴진다. Mac 은 늘 위에 글, 아래에 단추가 있는 카드다.
/// `more` 와 `side` 는 펴졌을 때만 보인다(Mac 은 늘). more 는 왼쪽 단추 뒤에, side 는 오른쪽 단추 앞에 놓인다.
/// `.bottomBar { Composer(open: isTyping) { 더하기 } field: { Editor(…) } more: { 폴더 } side: { 권한 } tail: { 보내기 } }`
public struct Composer<Top: View, Lead: View, Middle: View, More: View, Side: View, Tail: View>: View {
    private let open: Bool
    private let isTall: Bool
    private let isAimed: Bool
    private let isSlim: Bool
    private let foot: CGFloat
    private let top: Top
    private let lead: Lead
    private let field: Middle
    private let more: More
    private let side: Side
    private let tail: Tail
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.barMost) private var most
    #if os(macOS)
    @Environment(\.isEnabled) private var enabled
    #endif

    /// isTall 은 높은 창에서 넉넉하게(Mac). isAimed 는 끌고 온 파일을 놓을 자리인 동안(Mac). isSlim 은 조금 낮은 칸(아이폰의 메모). foot 은 아래에 비울 만큼. top 은 판 안에서 글 위에 놓는 것(Mac 만).
    public init(
        open: Bool = false, isTall: Bool = false, isAimed: Bool = false, isSlim: Bool = false, foot: CGFloat = pick(15, 8),
        @ViewBuilder lead: () -> Lead, @ViewBuilder field: () -> Middle,
        @ViewBuilder more: () -> More = { EmptyView() }, @ViewBuilder side: () -> Side = { EmptyView() },
        @ViewBuilder tail: () -> Tail, @ViewBuilder top: () -> Top = { EmptyView() }
    ) {
        self.open = open
        self.isTall = isTall
        self.isAimed = isAimed
        self.isSlim = isSlim
        self.foot = foot
        self.top = top()
        self.lead = lead()
        self.field = field()
        self.more = more()
        self.side = side()
        self.tail = tail()
    }

    public var body: some View {
        plate
            .environment(\.glassRoom, .panel)
            .keepsKeys()
            .frame(maxWidth: most)
            .padding(.horizontal, Extent.barSide)
            .padding(.bottom, foot)
    }

    #if os(macOS)
    /// 위에 창이 떠 쓸 수 없는 동안에는 물러나 보인다. 글과 보내기는 반쯤, 단추 그림은 더 옅게.
    private var plate: some View {
        let shape = RoundedRectangle(cornerRadius: 19, style: .continuous)
        return VStack(alignment: .leading, spacing: isTall ? 13 : 7) {
            Group {
                top
                field.padding(.horizontal, 6).padding(.vertical, 5).frame(maxWidth: .infinity, minHeight: isTall ? 46 : 39, alignment: .topLeading)
            }
            .opacity(enabled ? 1 : 0.5)
            HStack(spacing: Space.tight) {
                Group {
                    lead
                    more
                    Spacer(minLength: 0)
                    side
                }
                .opacity(enabled ? 1 : 0.36)
                tail.opacity(enabled ? 1 : 0.5)
            }
        }
        .padding(EdgeInsets(top: isTall ? 12 : 9, leading: 12, bottom: 10, trailing: 12))
        .background(Tone.card, in: shape)
        .overlay { shape.strokeBorder(isAimed ? Tone.strong : open && enabled ? Tone.strong.opacity(0.32) : Tone.edge, lineWidth: isAimed ? 2 : 1).allowsHitTesting(false) }
    }
    #else
    private var plate: some View {
        Fold(progress: open ? 1 : 0, edge: isSlim ? CGSize(width: 4, height: 2) : CGSize(width: 5, height: 3), lead: lead, field: field, more: more, side: side, tail: tail)
            .animation(calm ? nil : .smooth(duration: 0.26), value: open)
            .glass(RoundedRectangle(cornerRadius: 24, style: .continuous))
            .lively(open)
    }
    #endif
}

public extension EnvironmentValues {
    /// 쓰는 칸과 그 위에 뜨는 것의 가장 넓은 너비. Mac 의 대화 칸은 읽는 글과 같은 너비로 넓힌다.
    @Entry var barMost = Extent.home
}

extension EnvironmentValues {
    /// 작성칸이 펴진 만큼(0…1). 펴지면 단추의 동그란 바탕이 사라지고 조금 작아진다.
    @Entry var composerFold: CGFloat = 0
}

#if os(iOS)
/// 한 줄과 두 줄 사이. 글 상자가 내내 같은 자리(첫 뷰)에 있어 커서와 조합이 끊기지 않는다.
private struct Fold<Lead: View, Middle: View, More: View, Side: View, Tail: View>: View, Animatable {
    var progress: CGFloat
    let edge: CGSize
    let lead: Lead
    let field: Middle
    let more: More
    let side: Side
    let tail: Tail

    nonisolated var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    var body: some View {
        // 단추는 글이 비켜난 뒤에 나타난다
        let seen = max(0, min(1, (progress - 0.54) / 0.46))
        FoldLayout(progress: progress, edge: edge) {
            field.padding(EdgeInsets(top: 8, leading: 4 + 2 * progress, bottom: 8, trailing: 6)).frame(minHeight: 40)
            HStack(spacing: 0) { lead }
            HStack(spacing: 0) { if seen > 0 { more } }.opacity(seen).allowsHitTesting(seen > 0.6)
            HStack(spacing: 0) { if seen > 0 { side } }.opacity(seen).allowsHitTesting(seen > 0.6)
            HStack(spacing: 0) { tail }
        }
        .environment(\.composerFold, progress)
    }
}

private struct FoldLayout: Layout {
    let progress: CGFloat
    /// 판의 안쪽 여백.
    let edge: CGSize
    private static let row: CGFloat = 44

    /// 글이 단추의 자리로 넓어지는 만큼. 위로 비켜난 뒤에야 넓어진다.
    private var spread: CGFloat { max(0, min(1, (progress - 0.34) / 0.66)) }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        return CGSize(width: width, height: tall(field(in: width, subviews)) + (3 + Self.row) * progress + edge.height * 2)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 5 else { return }
        let box = field(in: bounds.width, subviews)
        subviews[0].place(
            at: CGPoint(x: bounds.minX + box.minX, y: bounds.minY + edge.height + 3 * progress + (tall(box) - box.height) / 2),
            proposal: ProposedViewSize(box.size)
        )
        let line = bounds.maxY - edge.height - Self.row / 2
        var (left, right) = (bounds.minX + edge.width, bounds.maxX - edge.width)
        for index in [1, 2] {
            subviews[index].place(at: CGPoint(x: left, y: line), anchor: .leading, proposal: .unspecified)
            left += subviews[index].sizeThatFits(.unspecified).width
        }
        for index in [4, 3] {
            subviews[index].place(at: CGPoint(x: right, y: line), anchor: .trailing, proposal: .unspecified)
            right -= subviews[index].sizeThatFits(.unspecified).width
        }
    }

    /// 글의 자리. 쉴 때는 양쪽 단추 사이, 펴지면 판의 너비.
    private func field(in width: CGFloat, _ subviews: Subviews) -> CGRect {
        guard subviews.count == 5 else { return .zero }
        let lead = subviews[1].sizeThatFits(.unspecified).width
        let tail = subviews[4].sizeThatFits(.unspecified).width
        let left = edge.width + lead + (8 - lead) * spread
        let right = edge.width + tail + (8 - tail) * spread
        let room = max(0, width - left - right)
        return CGRect(x: left, y: 0, width: room, height: subviews[0].sizeThatFits(ProposedViewSize(width: room, height: nil)).height)
    }

    private func tall(_ field: CGRect) -> CGFloat { max(field.height, Self.row - 5 * progress) }
}
#endif

/// 작성칸 안의 단추. 그림을 직접 그리는 것(AI 점, 폴더, 방패)에 쓴다. 그림 하나면 `GlassButton` 이 같은 꼴이 된다.
public struct ComposerTool<Face: View>: View {
    private let words: String
    private let lit: Bool
    private let action: () -> Void
    private let face: Face

    public init(_ words: String, lit: Bool = false, action: @escaping () -> Void, @ViewBuilder face: () -> Face) {
        self.words = words
        self.lit = lit
        self.action = action
        self.face = face()
    }

    public var body: some View {
        Button(action: action) { face }
            .buttonStyle(ToolStyle(lit: lit))
            .tip(words)
            .accessibilityLabel(words)
    }
}

/// 누르면 시스템의 메뉴가 열리는 작성칸의 단추. 꼴은 `ComposerTool` 과 같다.
///
///     ComposerMenu(say("맡길 AI"), value: "Claude") { Picker(…) { … } } face: { EngineDot(.claude, side: 11) }
public struct ComposerMenu<Lines: View, Face: View>: View {
    private let words: String
    private let value: String?
    private let detail: String?
    private let lines: () -> Lines
    private let face: Face

    /// value 는 지금 고른 것. detail 은 화면 읽기에만 더 알리는 것(폴더의 길).
    public init(_ words: String, value: String? = nil, detail: String? = nil, @ViewBuilder lines: @escaping () -> Lines, @ViewBuilder face: () -> Face) {
        self.words = words
        self.value = value
        self.detail = detail
        self.lines = lines
        self.face = face()
    }

    public var body: some View {
        menu
            .menuOrder(.fixed)
            .accessibilityLabel(value.map { "\(words), \($0)" } ?? words)
            .accessibilityValue(detail ?? "")
    }

    #if os(macOS)
    private var menu: some View {
        Menu(content: lines) { face }
            .menuStyle(.button)
            .buttonStyle(ToolStyle())
            .menuIndicator(.hidden)
            .fixedSize()
            .help((detail ?? value).map { "\(words) · \($0)" } ?? words)
    }
    #else
    private var menu: some View {
        Menu(content: lines) { ToolFace(lit: false, label: face) }
    }
    #endif
}

private struct ToolStyle: ButtonStyle {
    var lit = false

    func makeBody(configuration: Configuration) -> some View {
        ToolFace(lit: lit || configuration.isPressed, label: configuration.label)
    }
}

private struct ToolFace<Label: View>: View {
    let lit: Bool
    let label: Label
    @Environment(\.composerFold) private var fold
    @State private var over = false

    var body: some View {
        #if os(macOS)
        label
            .frame(minWidth: 28, minHeight: 28)
            .background(lit ? Tone.chosen : over ? Tone.hover : .clear, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .contentShape(Rectangle())
            .onHover { over = $0 }
        #else
        label
            .frame(minWidth: 44, minHeight: 44)
            .background { Capsule().inset(by: 3 + 2 * fold).fill(lit ? Tone.chosen : Tone.dip.opacity(1 - fold)) }
            .contentShape(Capsule())
        #endif
    }
}
