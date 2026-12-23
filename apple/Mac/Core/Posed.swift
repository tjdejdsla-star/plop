#if DEBUG
import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창 밖의 것들을 숨은 창에 그려 보는 자리. 진짜 메뉴 막대와 노치, 알림에는 아무것도 올리지 않는다.
///
///     tools/shot.sh mac out/bar          signs · island · island-open · going · going-open · quick · trouble
///     tools/shot.sh mac out/first-ai     첫 실행의 장면(`FirstGuide.Step`)
struct Posed: View {
    private enum Pose: String { case bar, signs, island, islandOpen = "island-open", going, goingOpen = "going-open", quick, trouble }
    private let pose: Pose?
    private let step: FirstGuide.Step?
    private let computers: Computers

    init?(_ name: String, _ computers: Computers) {
        guard name.hasPrefix("out/") else { return nil }
        let name = String(name.dropFirst(4))
        pose = Pose(rawValue: name)
        step = name.hasPrefix("first-") ? FirstGuide.Step(rawValue: String(name.dropFirst(6))) : nil
        if pose == nil, step == nil { return nil }
        self.computers = computers
    }

    var body: some View {
        ZStack(alignment: .top) {
            LinearGradient(colors: [.gray.opacity(0.5), .gray.opacity(0.25)], startPoint: .top, endPoint: .bottom)
            switch pose {
            case .bar: BarView(computers: computers, show: { _ in }, quit: {}).padding(.top, Space.wide)
            case .trouble: BarView(computers: computers, show: { _ in }, quit: {}).environment(Self.broken).padding(.top, Space.wide).task { await Self.broken.start() }
            case .signs: signs
            case .island: IslandHold(computers: computers, isOpen: false)
            case .islandOpen: IslandHold(computers: computers, isOpen: true)
            case .going: IslandHold(computers: computers, isOpen: false, isQuiet: true)
            case .goingOpen: IslandHold(computers: computers, isOpen: true, isQuiet: true)
            case nil: if let plop = computers.plop, let step { FirstGuide(plop: plop, at: step, done: {}).furnished(by: plop) }
            case .quick: QuickView(state: Quick.State(isShown: true), computers: computers) { _ in }.padding(.top, Space.wide)
            }
        }
        .task { computers.appear() }
    }

    private static let broken = Keeper(
        Keeper.Hands(isSettled: true, mark: { nil }, listing: { .needsConsent }, list: {}, kick: { false }, isAnswering: { false }, openSettings: {}), kept: UserDefaults(suiteName: "plop-posed") ?? .standard)

    @ViewBuilder private var signs: some View {
        let glance = computers.plop?.glance ?? Glance()
        VStack(alignment: .leading, spacing: 0) {
            sign(Glance())
            sign(glance)
            sign(glance.quiet)
        }
        .padding(Space.wide)
    }

    private func sign(_ glance: Glance) -> some View {
        HStack(spacing: 0) {
            if let drop = BarSign.drop() { Image(nsImage: drop) }
            Text(AttributedString(BarSign.words(glance)))
        }
        .foregroundStyle(Tone.strong)
        .padding(.horizontal, 10)
        .frame(width: 160, height: 32, alignment: .leading)
        .background(Tone.desk)
        .accessibilityLabel(BarSign.spoken(glance))
    }
}

/// 진짜 노치의 자리를 흉내 낸 검은 칸 아래로 판이 나온다.
private struct IslandHold: View {
    let computers: Computers
    let isOpen: Bool
    /// 내 차례가 없는 것처럼.
    var isQuiet = false

    var body: some View {
        let now = computers.plop?.glance ?? Glance()
        let glance = isQuiet ? now.quiet : now
        ZStack(alignment: .top) {
            IslandView(state: Island.State(glance), computers: computers, isOpen: isOpen, show: { _ in }, hide: {}).frame(width: IslandView.room.width)
            Capsule().fill(.black).frame(width: 184, height: 34)
        }
        .id(glance.sign)
    }
}

private extension Glance {
    /// 내 차례가 없을 때.
    var quiet: Glance {
        var other = self
        other.turns = 0
        return other
    }
}
#endif
