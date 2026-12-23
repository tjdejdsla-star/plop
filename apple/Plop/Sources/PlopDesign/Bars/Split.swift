#if os(macOS)
import SwiftUI

/// 끌어서 너비를 바꾸는 옆 칸. 너비를 이름으로 기억하고, 사이를 두 번 누르면 처음 너비로 돌아간다.
/// `Split("list", width: 280, range: 224...410) { 목록 } main: { 대화 }`
public struct Split<Side: View, Main: View>: View {
    private let edge: HorizontalEdge
    private let usual: CGFloat
    private let range: ClosedRange<CGFloat>
    private let shown: Bool
    private let side: Side
    private let main: Main
    @AppStorage private var saved: Double
    @State private var dragged: CGFloat?

    public init(
        _ name: String, _ edge: HorizontalEdge = .leading, width: CGFloat, range: ClosedRange<CGFloat>,
        shown: Bool = true, @ViewBuilder side: () -> Side, @ViewBuilder main: () -> Main
    ) {
        self.edge = edge
        usual = width
        self.range = range
        self.shown = shown
        self.side = side()
        self.main = main()
        _saved = AppStorage(wrappedValue: Double(width), "split.\(name)")
    }

    public var body: some View {
        HStack(spacing: 0) {
            if edge == .leading { sidePart }
            main.frame(maxWidth: .infinity, maxHeight: .infinity)
            if edge == .trailing { sidePart }
        }
        .animation(Move.screen, value: shown)
    }

    @ViewBuilder private var sidePart: some View {
        if shown {
            side
                .frame(width: width)
                .frame(maxHeight: .infinity)
                .overlay(alignment: edge == .leading ? .trailing : .leading) {
                    Grip(width: width, moving: dragged != nil, drag: drag, drop: drop, reset: { saved = Double(usual) }, nudge: nudge)
                        .offset(x: edge == .leading ? Grip.reach / 2 : -Grip.reach / 2)
                }
                .zIndex(1)
                .transition(.move(edge: edge == .leading ? .leading : .trailing).combined(with: .opacity))
        }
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

/// 칸 사이의 손잡이. 평소에는 가는 선이고 마우스가 닿으면 또렷해진다.
private struct Grip: View {
    static let reach: CGFloat = 9
    let width: CGFloat
    let moving: Bool
    let drag: (CGFloat) -> Void
    let drop: () -> Void
    let reset: () -> Void
    let nudge: (CGFloat) -> Void
    @State private var over = false

    var body: some View {
        ZStack {
            Rectangle().fill(Tone.line).frame(width: 1)
            Capsule().fill(Tone.strong.opacity(0.28)).frame(width: 3)
                .opacity(over || moving ? 1 : 0)
                .animation(Move.small, value: over || moving)
        }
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
        .accessibilityLabel(String(localized: "칸 너비", bundle: .module))
        .accessibilityValue("\(Int(width))")
        .accessibilityAdjustableAction { nudge($0 == .increment ? 16 : -16) }
    }
}
#endif
