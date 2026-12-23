#if DEBUG
import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창 밖의 것들을 숨은 창에 그려 보는 자리. 진짜 메뉴 막대와 노치, 알림에는 아무것도 올리지 않는다.
///
///     tools/shot.sh mac out/bar          signs · island · island-open · going · going-open · quick · quick-answer · trouble
///     tools/shot.sh mac out/first-ai     첫 실행의 장면(`FirstGuide.Step`)
struct Posed: View {
    private enum Pose: String { case bar, signs, island, islandOpen = "island-open", going, goingOpen = "going-open", quick, quickAnswer = "quick-answer", trouble }
    private let pose: Pose?
    private let step: FirstGuide.Step?
    private let computers: Computers
    /// 큰 창에서 열었을 자리. 여기에는 큰 창이 없어 글로 보인다.
    @State private var went: String?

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
            case .bar: BarView(computers: computers, show: go, quit: { went = "plop 끄기" }).padding(.top, Space.wide)
            case .trouble: BarView(computers: computers, show: go, quit: { went = "plop 끄기" }).environment(Self.broken).padding(.top, Space.wide).task { await Self.broken.start() }
            case .signs: signs
            case .island: IslandHold(computers: computers, isOpen: false, show: go)
            case .islandOpen: IslandHold(computers: computers, isOpen: true, show: go)
            case .going: IslandHold(computers: computers, isOpen: false, isQuiet: true, show: go)
            case .goingOpen: IslandHold(computers: computers, isOpen: true, isQuiet: true, show: go)
            case nil: if let plop = computers.plop, let step { FirstGuide(plop: plop, at: step, done: { went = "첫 화면" }).furnished(by: plop) }
            case .quickAnswer: QuickView(state: Self.asking, computers: computers, show: go).padding(.top, Space.wide).task { await ask() }
            case .quick: QuickView(state: Quick.State(isShown: true), computers: computers, show: go).padding(.top, Space.wide)
            }
        }
        .overlay(alignment: .bottom) { if let went { Text(verbatim: "→ \(went)").type(.sub).padding(Space.small) } }
        .task { computers.appear() }
    }

    private func go(_ place: Place?) { went = place.map { String(describing: $0) } ?? "보던 그대로" }

    private static let asking = Quick.State(isShown: true)

    private func ask() async {
        try? await Task.sleep(for: .seconds(1))
        guard let plop = computers.plop else { return }
        let pen = plop.pens[.home]
        pen.put("꽃 배달 문구를 짧게 하나만 지어 줘")
        guard let line = pen.take() else { return }
        Self.asking.asked.append(line.id)
        plop.send(line)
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
    let show: (Place?) -> Void
    @State private var isHidden = false

    var body: some View {
        let now = computers.plop?.glance ?? Glance()
        let glance = isHidden ? Glance() : isQuiet ? now.quiet : now
        ZStack(alignment: .top) {
            IslandView(state: Island.State(glance), computers: computers, isOpen: isOpen, show: show, hide: { isHidden = true }).frame(width: IslandView.room.width)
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
