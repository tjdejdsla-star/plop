import PlopDesign
import PlopScreens
import SwiftUI

/// 아래 탭 넷. 판 없이 그림만 놓이고, 고른 자리에 유리 알약이 미끄러져 온다. 알약은 손가락으로 끌 수도 있다.
struct TabStrip: View {
    static let height: CGFloat = 48
    private static let cell = CGSize(width: 72, height: height)
    private static let pill = CGSize(width: 64, height: 42)

    /// 탭에 없는 화면이 놓여 있으면 nil. 그동안 알약도 없다.
    let chosen: Paths.Tab?
    let slide: Slide
    let pick: (Paths.Tab) -> Void
    /// 알약의 두 끝. 가는 쪽 끝이 먼저 닿아 옮겨 가는 동안 길어진다.
    @State private var ends = Ends(at: 0)
    @State private var grip: CGFloat?
    @State private var turns = 0.0
    @State private var isTyping = false
    @Environment(\.accessibilityReduceMotion) private var isCalm
    @Environment(\.colorScheme) private var scheme

    private struct Ends: Equatable {
        var left: CGFloat
        var right: CGFloat

        init(at middle: CGFloat) { (left, right) = (middle - pill.width / 2, middle + pill.width / 2) }
    }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Paths.Tab.allCases) { tab in
                Button { tap(tab) } label: { face(tab) }
                    .buttonStyle(.plain)
                    .accessibilityLabel(tab.name)
                    .accessibilityAddTraits(tab == chosen ? [.isSelected, .isTabBar] : .isTabBar)
            }
        }
        .background(alignment: .leading) { if chosen != nil { glass } }
        .simultaneousGesture(drag)
        .opacity(isTyping ? 0 : 1)
        .allowsHitTesting(!isTyping)
        .ignoresSafeArea(.keyboard)
        .onChange(of: chosen, initial: true) { old, new in if let new { move(to: middle(new), animated: old != nil && old != new) } }
        .onChange(of: slide.pulled) { follow() }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in type(true) }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in type(false) }
        .lively(chosen)
    }

    private func face(_ tab: Paths.Tab) -> some View {
        let isChosen = tab == chosen
        return Glyph(tab.icon, tab.side(isChosen), .medium, filled: isChosen)
            .rotationEffect(.degrees(tab == .home ? turns * 360 : 0))
            .foregroundStyle(Tone.strong)
            .opacity(isChosen ? 1 : 0.5)
            .animation(Move.small, value: isChosen)
            .frame(width: Self.cell.width, height: Self.cell.height)
            .contentShape(Rectangle())
            .dynamicTypeSize(.large)
    }

    private var glass: some View {
        Color.clear
            .frame(width: max(Self.pill.height, ends.right - ends.left), height: Self.pill.height)
            .glass(Capsule(), tint: .white.opacity(scheme == .dark ? 0.12 : 0.55))
            .shadow(color: .black.opacity(0.14), radius: 9, y: 4)
            .offset(x: ends.left)
            .allowsHitTesting(false)
    }

    private func middle(_ tab: Paths.Tab) -> CGFloat { (CGFloat(tab.order) + 0.5) * Self.cell.width }

    private func tap(_ tab: Paths.Tab) {
        if tab == .home, !isCalm { withAnimation(.timingCurve(0.4, 0, 0.2, 1, duration: 0.9)) { turns += 1 } }
        pick(tab)
    }

    private func move(to middle: CGFloat, animated: Bool) {
        let goal = Ends(at: middle)
        guard animated, !isCalm else { return ends = goal }
        let first = Animation.spring(response: 0.3, dampingFraction: 1), last = Animation.spring(response: 0.4, dampingFraction: 1)
        withAnimation(goal.left > ends.left ? last : first) { ends.left = goal.left }
        withAnimation(goal.left > ends.left ? first : last) { ends.right = goal.right }
    }

    /// 손가락이 화면을 미는 동안은 알약도 그만큼 간다.
    private func follow() {
        guard let chosen else { return }
        guard let pulled = slide.pulled else { return move(to: middle(chosen), animated: true) }
        ends = Ends(at: middle(chosen) + (middle(pulled.toward) - middle(chosen)) * pulled.part)
    }

    private var drag: some Gesture {
        DragGesture(minimumDistance: 8)
            .onChanged { touch in
                guard let chosen else { return }
                let from = grip ?? middle(chosen)
                if grip == nil {
                    // 알약을 잡았을 때만 끌린다
                    guard abs(touch.startLocation.x - from) < Self.pill.width / 2 else { return }
                    grip = from
                }
                let whole = Self.cell.width * CGFloat(Paths.Tab.allCases.count)
                ends = Ends(at: min(max(from + touch.translation.width, Self.cell.width / 2), whole - Self.cell.width / 2))
            }
            .onEnded { _ in
                guard grip != nil else { return }
                grip = nil
                let spot = Int((ends.left + ends.right) / 2 / Self.cell.width)
                let tab = Paths.Tab.allCases[min(max(spot, 0), Paths.Tab.allCases.count - 1)]
                if tab == chosen { move(to: middle(tab), animated: true) } else { pick(tab) }
            }
    }

    private func type(_ on: Bool) { withAnimation(.easeOut(duration: 0.18)) { isTyping = on } }
}

private extension Paths.Tab {
    /// 그림마다 눈에 같은 크기로 보이는 값이 다르다.
    func side(_ isChosen: Bool) -> CGFloat {
        switch self {
        case .home: 17
        case .memos: isChosen ? 18 : 20
        case .bench: 18.5
        case .projects: 20
        }
    }
}
