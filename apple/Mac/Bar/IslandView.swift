import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import PlopWater
import SwiftUI

/// 노치의 판. 접혀 있을 때는 카메라 양옆만 쓰고, 마우스를 올리면 아래로 펼쳐진다.
struct IslandView: View {
    static let room = CGSize(width: 420, height: 800)

    let state: Island.State
    let computers: Computers
    let show: (Place?) -> Void
    let hide: () -> Void
    /// 펼쳐지고 접힐 때.
    let stretch: (Bool) -> Void
    @State private var isOpen: Bool
    @State private var leaving: Task<Void, Never>?

    init(
        state: Island.State, computers: Computers, isOpen: Bool = false, show: @escaping (Place?) -> Void, hide: @escaping () -> Void,
        stretch: @escaping (Bool) -> Void = { _ in }
    ) {
        self.state = state
        self.computers = computers
        self.show = show
        self.hide = hide
        self.stretch = stretch
        _isOpen = State(initialValue: isOpen)
    }

    var body: some View {
        if let plop = computers.plop {
            ZStack(alignment: .top) {
                Color.clear
                if state.islet.face != .none { card(plop).transition(.opacity) }
            }
            .animation(.easeInOut(duration: 0.2), value: state.islet.face == .none)
            .animation(Self.open, value: state.islet.face)
            .onChange(of: isOpen) { stretch(isOpen) }
            // 노치는 언제나 검다. 밝은 화면에서도 글은 어두운 쪽으로 그린다
            .environment(\.colorScheme, .dark)
            .furnished(by: plop)
            .preferredColorScheme(.dark)
            .environment(\.go, Go { place in
                isOpen = false
                show(place)
            })
        }
    }

    private static let open = Animation.spring(response: 0.26, dampingFraction: 0.84)
    private static let opened: CGFloat = 368
    /// 접힌 너비. 카메라 양옆으로 그림 하나씩 놓일 만큼.
    static func closed(_ notch: CGSize) -> CGFloat { max(268, notch.width + 84) }

    private func card(_ plop: Plop) -> some View {
        VStack(spacing: 0) {
            IslandHead(face: state.islet.face, isOpen: isOpen, notch: state.notch, hide: hide)
            if isOpen {
                IslandMore(plop: plop, face: state.islet.face, most: state.most - state.notch.height)
                    .transition(.opacity)
            }
        }
        .frame(width: isOpen ? Self.opened : Self.closed(state.notch))
        .background(.black, in: shape)
        .overlay { shape.stroke(.white.opacity(isOpen ? 0.14 : 0.1), lineWidth: 0.5) }
        .clipShape(shape)
        .contentShape(shape)
        .onHover(perform: hover)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("plop")
    }

    private var shape: UnevenRoundedRectangle {
        let radius: CGFloat = isOpen ? 24 : 14
        return UnevenRoundedRectangle(bottomLeadingRadius: radius, bottomTrailingRadius: radius, style: .continuous)
    }

    /// 올리면 바로, 떠나면 조금 있다가. 단추로 건너가다 잠깐 벗어나도 접히지 않는다.
    private func hover(_ isOver: Bool) {
        leaving?.cancel()
        if isOver { return withAnimation(Self.open) { isOpen = true } }
        leaving = Task {
            try? await Task.sleep(for: .milliseconds(260))
            if !Task.isCancelled { withAnimation(Self.open) { isOpen = false } }
        }
    }
}

/// 카메라 양옆의 줄. 가운데는 카메라가 가려 아무것도 놓지 않는다.
private struct IslandHead: View {
    let face: Islet.Face
    let isOpen: Bool
    let notch: CGSize
    let hide: () -> Void
    @Environment(\.go) private var go

    var body: some View {
        HStack(spacing: 0) {
            left.frame(maxWidth: .infinity, alignment: .leading)
            Color.clear.frame(width: notch.width)
            right.frame(maxWidth: .infinity, alignment: .trailing)
        }
        .padding(.horizontal, isOpen ? 10 : 12)
        .frame(height: notch.height)
        .accessibilityElement(children: isOpen ? .contain : .ignore)
        .accessibilityLabel(spoken)
    }

    @ViewBuilder private var left: some View {
        if isOpen {
            GlassButton(.plop, say("plop 열기"), size: .small) { go(.home) }
        } else {
            switch face {
            case .ended: Glyph(.check, 13, .semibold).foregroundStyle(Tone.strong)
            default: WaterDrop(size: 18)
            }
        }
    }

    @ViewBuilder private var right: some View {
        if isOpen {
            GlassButton(.close, say("지금만 숨기기"), size: .small, action: hide)
        } else {
            switch face {
            case .turns(let count): Badge(count, turn: true)
            case .going(let one):
                if let share = one.share { ProgressRing(share) } else { ThinkingDots() }
            default: EmptyView()
            }
        }
    }

    private var spoken: String {
        switch face {
        case .none: ""
        case .turns(let count): say("내 차례 \(count)개")
        case .going(let one): say("\(one.title) 하는 중")
        case .ended(let title): say("\(title) 끝남")
        }
    }
}

/// 펼친 속: 내 차례면 카드 셋까지, 아니면 하는 일 하나.
private struct IslandMore: View {
    let plop: Plop
    let face: Islet.Face
    let most: CGFloat
    @Environment(\.go) private var go

    var body: some View {
        switch face {
        case .turns: turns
        case .going(let one): going(one)
        case .ended(let title):
            Row(title, sub: say("끝났어요"), opens: true) { go(.record) } lead: { EmptyView() } tail: { EmptyView() }.padding(8)
        case .none: EmptyView()
        }
    }

    private var turns: some View {
        ScrollView {
            VStack(spacing: Space.small) {
                ForEach(plop.work.turns.prefix(3)) { TurnCard($0, .small) }
                if plop.work.turns.count > 3 { WordButton(say("내 차례 \(plop.work.turns.count - 3)개 더"), .next, step: .sub) { go(.turns) } }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, Space.medium)
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.never)
        .frame(maxHeight: most)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func going(_ one: Glance.Going) -> some View {
        Button { go(.thread(one.id)) } label: {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 7) {
                    if let ai = one.ai { EngineDot(ai.dot) }
                    Text(one.title).type(.row, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                    Spacer(minLength: Space.small)
                    if let count = one.count { Text(count).type(.sub).foregroundStyle(Tone.muted).monospacedDigit() }
                }
                if let now = one.now { Text(now).type(.sub).foregroundStyle(Tone.muted).lineLimit(2).multilineTextAlignment(.leading) }
                if let share = one.share { IslandBar(share: share) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 18)
            .padding(.vertical, 14)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

private struct IslandBar: View {
    let share: Double

    var body: some View {
        Capsule().fill(Tone.line).frame(height: 3)
            .overlay(alignment: .leading) {
                GeometryReader { room in Capsule().fill(Tone.strong).frame(width: max(6, room.size.width * min(share, 1))) }
            }
            .animation(Move.small, value: share)
            .accessibilityHidden(true)
    }
}
