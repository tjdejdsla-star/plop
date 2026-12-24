#if os(macOS)
import SwiftUI

/// 끌어서 너비를 바꾸는 옆 칸. 너비를 이름으로 기억하고, 사이를 두 번 누르면 처음 너비로 돌아간다.
/// `Split("list", width: 280, range: 224...410) { 목록 } main: { 대화 }`
/// whole 이면 옆 칸이 자리를 다 쓰고 main 은 없다. 옆 칸은 그대로 이어져 굴린 자리를 잃지 않는다.
public struct Split<Side: View, Main: View>: View {
    private let edge: HorizontalEdge
    private let usual: CGFloat
    private let range: ClosedRange<CGFloat>
    private let shown: Bool
    private let whole: Bool
    private let side: Side
    private let main: Main
    @AppStorage private var saved: Double
    @State private var dragged: CGFloat?

    public init(
        _ name: String, _ edge: HorizontalEdge = .leading, width: CGFloat, range: ClosedRange<CGFloat>,
        shown: Bool = true, whole: Bool = false, @ViewBuilder side: () -> Side, @ViewBuilder main: () -> Main
    ) {
        self.edge = edge
        usual = width
        self.range = range
        self.shown = shown
        self.whole = whole
        self.side = side()
        self.main = main()
        _saved = AppStorage(wrappedValue: Double(width), "split.\(name)")
    }

    public var body: some View {
        HStack(spacing: 0) {
            if edge == .leading { sidePart }
            if !(whole && shown) { main.frame(maxWidth: .infinity, maxHeight: .infinity) }
            if edge == .trailing { sidePart }
        }
        .animation(Move.screen, value: shown)
    }

    @ViewBuilder private var sidePart: some View {
        if shown {
            side
                .frame(minWidth: whole ? 0 : width, maxWidth: whole ? .infinity : width, maxHeight: .infinity)
                .overlay(alignment: edge == .leading ? .trailing : .leading) { if !whole { grip } }
                .zIndex(1)
                .transition(.move(edge: edge == .leading ? .leading : .trailing).combined(with: .opacity))
        }
    }

    private var grip: some View {
        Grip(width: width, moving: dragged != nil, drag: drag, drop: drop, reset: { saved = Double(usual) }, nudge: nudge)
            .offset(x: edge == .leading ? Grip.reach / 2 : -Grip.reach / 2)
    }

    private var width: CGFloat { clamp(dragged ?? CGFloat(saved)) }
    private func clamp(_ value: CGFloat) -> CGFloat { min(max(value, range.lowerBound), range.upperBound) }

    private func drag(_ moved: CGFloat) {
        dragged = clamp(CGFloat(saved) + (edge == .leading ? moved : -moved))
    }

    private func drop() {
        if let dragged { saved = Double(dragged) }
        dragged = nil
    }

    private func nudge(_ by: CGFloat) { saved = Double(clamp(CGFloat(saved) + by)) }
}

/// 두 칸 사이에 놓이는 손잡이. 너비는 바깥이 쥔다. 두 번 누르면 nil 을 알려 처음 너비로 돌아가게 한다.
public struct DeskGrip: View {
    public static let gap: CGFloat = 7
    private let words: String
    private let width: CGFloat
    private let isTrailing: Bool
    private let change: (CGFloat?) -> Void
    @State private var from: CGFloat?

    /// isTrailing 은 손잡이의 오른쪽 칸을 넓히고 줄이는 것일 때.
    public init(_ words: String, width: CGFloat, isTrailing: Bool = false, change: @escaping (CGFloat?) -> Void) {
        self.words = words
        self.width = width
        self.isTrailing = isTrailing
        self.change = change
    }

    public var body: some View {
        Grip(
            width: width, moving: from != nil,
            drag: { moved in
                if from == nil { from = width }
                change((from ?? width) + (isTrailing ? -moved : moved))
            },
            drop: { from = nil }, reset: { change(nil) }, nudge: { change(width + $0) }, words: words
        )
        .help(String(localized: "\(words) 조절 · 두 번 누르면 기본 너비", bundle: .module))
    }
}

/// 칸 사이의 손잡이. 칸들은 저마다 테두리가 있어 평소에는 보이지 않고, 마우스가 닿으면 나타난다.
private struct Grip: View {
    static let reach: CGFloat = DeskGrip.gap
    let width: CGFloat
    let moving: Bool
    let drag: (CGFloat) -> Void
    let drop: () -> Void
    let reset: () -> Void
    let nudge: (CGFloat) -> Void
    var words = String(localized: "칸 너비", bundle: .module)
    @State private var over = false

    var body: some View {
        Capsule().fill(Tone.strong.opacity(0.24)).frame(width: 2)
            .padding(.vertical, 110)
            .opacity(over || moving ? 1 : 0)
            .animation(Move.small, value: over || moving)
        .frame(width: Self.reach)
        .contentShape(Rectangle())
        .pointerStyle(.columnResize)
        .onHover { over = $0 }
        .onTapGesture(count: 2, perform: reset)
        .gesture(
            DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { drag($0.translation.width) }
                .onEnded { _ in drop() }
        )
        .accessibilityElement()
        .accessibilityLabel(words)
        .accessibilityValue("\(Int(width))")
        .accessibilityAdjustableAction { nudge($0 == .increment ? 16 : -16) }
    }
}
#endif
