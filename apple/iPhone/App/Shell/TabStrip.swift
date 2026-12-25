import PlopDesign
import PlopScreens
import PlopWater
import SwiftUI

/// 아래 탭 넷. 판 없이 그림만 놓이고, 고른 자리에 유리 알약이 미끄러져 온다. 알약은 손가락으로 끌 수도 있다.
struct TabStrip: View {
    static let height: CGFloat = 48
    private static let cell = CGSize(width: 72, height: height)

    /// 탭에 없는 화면이 놓여 있으면 nil. 그동안 알약도 없다.
    let chosen: Paths.Tab?
    let slide: Slide
    let pick: (Paths.Tab) -> Void
    @State private var bead = Bead()
    @State private var grip: CGFloat?
    @State private var spin = Spin()
    @State private var isTyping = false
    @Environment(\.accessibilityReduceMotion) private var isCalm

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Paths.Tab.allCases) { tab in
                Button { tap(tab) } label: { face(tab) }
                    .buttonStyle(TabTouch { slide.pressed = $0 ? tab : nil })
                    .accessibilityLabel(tab.name)
                    .accessibilityAddTraits(tab == chosen ? [.isSelected, .isTabBar] : .isTabBar)
            }
        }
        .background(alignment: .leading) { if chosen != nil { BeadGlass(bead: bead, cell: Self.cell.width) } }
        .simultaneousGesture(drag)
        .opacity(isTyping ? 0 : 1)
        .allowsHitTesting(!isTyping)
        .ignoresSafeArea(.keyboard)
        .onChange(of: chosen, initial: true) { old, new in if let new { bead.go(to: CGFloat(new.order), isCalm: isCalm || old == nil || old == new) } }
        .onChange(of: slide.pulled) { follow() }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in type(true) }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in type(false) }
    }

    private func face(_ tab: Paths.Tab) -> some View {
        let isChosen = bead.near.map { $0 == tab.order && chosen != nil } ?? (tab == chosen)
        return Group {
            if tab == .home { WaterLogo(height: 24, spin: spin.turns, turn: .half).offset(x: 1.5, y: 3) } else { Glyph(tab.icon, tab.side(isChosen), .medium, filled: isChosen) }
        }
            .foregroundStyle(Tone.strong)
            .opacity(isChosen ? 1 : 0.5)
            // 끌 때만 서서히 찬다. 누르면 고른 순간 바로 바뀐다
            .animation(isCalm || bead.near == nil ? nil : .easeOut(duration: 0.16), value: isChosen)
            .frame(width: Self.cell.width, height: Self.cell.height)
            .contentShape(Rectangle())
            .dynamicTypeSize(.large)
    }

    private func tap(_ tab: Paths.Tab) {
        if tab == .home {
            Taste.drip()
            spin.go()
        }
        pick(tab)
    }

    /// 손가락이 화면을 미는 동안은 알약도 그만큼 간다.
    private func follow() {
        guard let chosen else { return }
        guard let pulled = slide.pulled else { return bead.go(to: CGFloat(chosen.order), speed: slide.speed, isCalm: isCalm) }
        bead.hold(at: CGFloat(chosen.order) + CGFloat(pulled.toward.order - chosen.order) * pulled.part)
    }

    private var drag: some SwiftUI.Gesture {
        DragGesture(minimumDistance: 8)
            .onChanged { touch in
                guard chosen != nil else { return }
                let from = grip ?? bead.at
                grip = from
                bead.hold(at: min(Self.last + 0.2, max(-0.2, from + touch.translation.width / Self.cell.width)))
            }
            .onEnded { touch in
                guard grip != nil else { return }
                grip = nil
                // 놓을 때의 빠르기만큼 더 나아간 자리의 탭으로
                let speed = touch.velocity.width / Self.cell.width
                let tab = Paths.Tab.allCases[Int(min(Self.last, max(0, (bead.at + speed * 0.08).rounded())))]
                bead.go(to: CGFloat(tab.order), speed: speed, isCalm: isCalm)
                if tab != chosen { pick(tab) }
            }
    }

    private static let last = CGFloat(Paths.Tab.allCases.count - 1)

    private func type(_ on: Bool) {
        slide.isTyping = on
        withAnimation(.easeOut(duration: 0.18)) { isTyping = on }
    }
}

/// 누를 때마다 고리가 반 바퀴 돈다. 도는 동안 다시 누르면 하던 대로 돈다.
private struct Spin {
    private(set) var turns = 0
    private var at = ContinuousClock.now - .seconds(1)

    mutating func go() {
        guard at.duration(to: .now) > .seconds(0.9) else { return }
        (turns, at) = (turns + 1, .now)
    }
}

private struct TabTouch: ButtonStyle {
    let press: (Bool) -> Void

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.7 : 1).onChange(of: configuration.isPressed) { press($1) }
    }
}

/// 고른 자리에 앉는 물방울. 장마다 스스로 움직여, 옮겨 가던 중에 다시 눌러도 그 자리와 빠르기에서 이어진다.
@Observable private final class Bead {
    /// 몇 번째 칸에 있나.
    private(set) var at: CGFloat = 0
    /// 초마다 몇 칸.
    private(set) var speed: CGFloat = 0
    private(set) var isMoving = false
    /// 손가락이 끄는 동안 가장 가까운 칸. 그 그림의 속이 먼저 찬다.
    private(set) var near: Int?
    @ObservationIgnored private var goal: CGFloat = 0
    private static let pace: CGFloat = 18

    func hold(at spot: CGFloat) {
        (at, speed, isMoving) = (spot, 0, false)
        let now = max(0, Int(spot.rounded()))
        if near != now { near = now }
    }

    func go(to spot: CGFloat, speed: CGFloat? = nil, isCalm: Bool) {
        near = nil
        goal = spot
        guard !isCalm, abs(spot - at) > 0.001 || abs(speed ?? 0) > 0.1 else { return (at, self.speed, isMoving) = (spot, 0, false) }
        if let speed { self.speed = speed }
        isMoving = true
    }

    /// 튀지 않고 닿는 용수철.
    func step(_ time: CGFloat) {
        let far = at - goal, push = speed + Self.pace * far, fade = exp(-Self.pace * time)
        at = goal + (far + push * time) * fade
        speed = (speed - Self.pace * push * time) * fade
        if abs(at - goal) < 0.002, abs(speed) < 0.02 { (at, speed, isMoving) = (goal, 0, false) }
    }
}

/// 빠를수록 옆으로 늘어나고 그만큼 납작해진다. 물의 부피는 그대로다.
private struct BeadGlass: View {
    let bead: Bead
    let cell: CGFloat
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let long = 1 + 0.6 * min(1, abs(bead.speed) / 11), width = 64 * long
        Color.clear
            .frame(width: width, height: 42 / long.squareRoot())
            .glass(Capsule(), tint: .white.opacity(scheme == .dark ? 0.12 : 0.55))
            .shadow(color: .black.opacity(0.14), radius: 9, y: 4)
            .offset(x: (bead.at + 0.5) * cell - width / 2)
            .frame(height: TabStrip.height)
            .allowsHitTesting(false)
            .onFrame(bead.isMoving) { bead.step(CGFloat($0.step)) }
    }
}

private extension Paths.Tab {
    /// 그림마다 눈에 같은 크기로 보이는 값이 다르다.
    func side(_ isChosen: Bool) -> CGFloat {
        switch self {
        case .memos: isChosen ? 18 : 20
        case .bench: 17
        case .home, .projects: 20
        }
    }
}
