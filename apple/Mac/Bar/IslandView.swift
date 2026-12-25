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
            // 큰 창을 열지 않았어도 카드가 누가 맡았는지 안다
            .task(id: plop.id) { plop.threads.bench.know() }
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
                IslandMore(plop: plop, face: state.islet.face, most: state.most - state.notch.height, hide: hide)
                    .transition(.opacity)
            }
        }
        .frame(width: isOpen ? Self.opened : Self.closed(state.notch))
        .background(.black.opacity(0.94), in: shape)
        .overlay { shape.stroke(.white.opacity(isOpen ? 0.14 : 0.1), lineWidth: 1) }
        .clipShape(shape)
        .contentShape(shape)
        .onHover(perform: hover)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("plop")
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: isOpen ? 16 : 12, style: .circular) }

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

/// 노치의 글씨. 검은 판에 흰 글이라 앱의 글씨 단계를 쓰지 않는다.
private extension View {
    func island(_ size: CGFloat, _ weight: Font.Weight = .semibold, _ light: Double = 1) -> some View {
        font(.system(size: size, weight: weight)).foregroundStyle(.white.opacity(light)).lineLimit(1)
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
        .padding(.horizontal, 14)
        .frame(height: notch.height)
        .accessibilityElement(children: isOpen ? .contain : .ignore)
        .accessibilityLabel(spoken)
    }

    @ViewBuilder private var left: some View {
        if isOpen, case .turns(let count) = face {
            Button { go(.turns) } label: { Text(say("내 차례 \(count)")).island(12, .semibold, 0.62).fixedSize().frame(height: 24).contentShape(Rectangle()) }
                .buttonStyle(.plain)
        } else {
            HStack(spacing: 7) {
                Glyph(.plop, isOpen ? 11.5 : 10.7).foregroundStyle(.white)
                if isOpen { Text(phase).island(11, .semibold, 0.78).fixedSize() }
                if isOpen, case .going(let one) = face, let ai = one.ai { EngineDot(ai.dot, side: 7) }
            }
        }
    }

    @ViewBuilder private var right: some View {
        switch face {
        case .turns(let count):
            if isOpen {
                IslandClose(hide: hide)
            } else {
                Text(count, format: .number).font(.system(size: 11, weight: .bold).monospacedDigit()).foregroundStyle(.black)
                    .padding(.horizontal, 6).padding(.vertical, 1).background(.white, in: Capsule())
            }
        case .going(let one):
            if let count = one.count {
                Text(count).island(11, .semibold, isOpen ? 0.88 : 0.75).monospacedDigit()
            } else if !isOpen {
                if let ai = one.ai { EngineDot(ai.dot, side: 7) } else { Circle().fill(.white).frame(width: 7, height: 7) }
            }
        case .ended: if !isOpen { Glyph(.check, 10, .bold).foregroundStyle(.white) }
        case .none: EmptyView()
        }
    }

    private var phase: String {
        if case .ended = face { say("끝남") } else { say("하는 중") }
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

private struct IslandClose: View {
    let hide: () -> Void

    var body: some View {
        Button(action: hide) {
            Glyph(.close, 10, .semibold).foregroundStyle(.white.opacity(0.62)).frame(width: 24, height: 24)
                .background(.white.opacity(0.1), in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("지금만 숨기기"))
        .help(say("지금만 숨기기"))
    }
}

/// 펼친 속: 내 차례면 카드 셋까지, 아니면 하는 일 하나.
private struct IslandMore: View {
    let plop: Plop
    let face: Islet.Face
    let most: CGFloat
    let hide: () -> Void
    @Environment(\.go) private var go

    var body: some View {
        switch face {
        case .turns: turns
        case .going(let one): job(one.title, one.now, share: one.share) { go(.thread(one.id)) }
        case .ended(let title): job(title, say("끝났어요"), share: nil) { go(.record) }
        case .none: EmptyView()
        }
    }

    private var turns: some View {
        ScrollView {
            VStack(spacing: Space.small) { ForEach(plop.work.turns.prefix(3)) { TurnCard($0, .small) } }
                .padding(.horizontal, 14)
                .padding(.top, 8)
                .padding(.bottom, 14)
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.never)
        .frame(maxHeight: most)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func job(_ title: String, _ now: String?, share: Double?, _ open: @escaping () -> Void) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Button(action: open) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(title).island(14)
                    HStack(spacing: 6) {
                        if let now { Text(now).island(12, .medium, 0.72) }
                        Spacer(minLength: 6)
                        if plop.glance.going.count > 1 { Text(say("하는 중 \(plop.glance.going.count)")).island(11, .medium, 0.55).monospacedDigit() }
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if let share { IslandBar(share: share) }
            HStack(spacing: Space.small) {
                Button { go(.home) } label: {
                    Text(say("plop 열기")).island(11, .semibold, 0.9).padding(.horizontal, 10).padding(.vertical, 5)
                        .background(.white.opacity(0.14), in: Capsule())
                }
                .buttonStyle(.plain)
                Spacer(minLength: 4)
                IslandClose(hide: hide)
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 6)
        .padding(.bottom, 14)
    }
}

private struct IslandBar: View {
    let share: Double

    var body: some View {
        Capsule().fill(.white.opacity(0.16)).frame(height: 3)
            .overlay(alignment: .leading) {
                GeometryReader { room in Capsule().fill(.white.opacity(0.86)).frame(width: max(6, room.size.width * min(share, 1))) }
            }
            .animation(Move.small, value: share)
            .accessibilityHidden(true)
    }
}
