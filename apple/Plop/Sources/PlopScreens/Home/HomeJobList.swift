import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 아이폰 첫 화면에서 물방울 아래를 구르는 줄들. 끝은 쓰는 칸과 아래 탭 밑으로 비치며 지나간다.
struct HomeJobList: View {
    let plop: Plop
    let jobs: HomeJobs
    let piles: HomePiles
    /// 쓰는 칸과 아래 탭이 덮는 높이.
    let dock: CGFloat
    /// 답이 보이는 동안에는 남은 수를 알리지 않는다.
    let isQuiet: Bool
    let refresh: @MainActor () async -> Void
    @State private var sight = HomeSight()
    @State private var taps = 0
    @Environment(\.go) private var go
    @Environment(\.stand) private var stand

    var body: some View {
        let rows = jobs.rows(piles.open)
        ScrollViewReader { reader in
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(rows) { row in
                        face(row, reader)
                            .modifier(HomeSpot(id: row.id, dock: dock, sight: sight))
                            .transition(.opacity)
                    }
                    HomeRest(sight: sight)
                }
                .padding(.horizontal, Space.side)
                .animation(HomePiles.spring, value: rows.map(\.id))
            }
            .livelyScroll(bar: true)
            .lively(piles.open)
            .feel(taps)
            .scrollDismissesKeyboard(.interactively)
            .refreshable { await refresh() }
            .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 8 } action: { sight.hasPassed = $1 }
            .overlay(alignment: .top) { HomeFade(sight: sight) }
            .overlay(alignment: .bottom) {
                HomeMore(sight: sight, isHidden: isQuiet) {
                    guard let next = rows.first(where: { $0.isJob && sight.below.contains($0.id) }) else { return }
                    taps += 1
                    withAnimation(Self.glide) { reader.scrollTo(next.id, anchor: .center) }
                }
            }
        }
    }

    private static let glide = Animation.timingCurve(0.32, 0.72, 0, 1, duration: 0.38)

    @ViewBuilder private func face(_ row: HomeJobs.Row, _ reader: ScrollViewProxy) -> some View {
        switch row {
        case .line(let line): HomeJobRow(line: line) { go(.job(line.id)) }.offers(job: line.id, plop)
        case .inside(let line):
            HomeJobRow(line: line) { go(.job(line.id)) }.offers(job: line.id, plop).padding(.leading, Space.large).opacity(piles.isFading ? 0 : 1)
        case .pile(let pile):
            HomePileRow(pile: pile, isOpen: piles.open?.pile == pile.id) {
                taps += 1
                piles.press(pile)
                // 아래쪽에서 펼치면 나온 줄이 쓰는 칸에 가린다
                if piles.open?.pile != pile.id, sight.low.contains(pile.id) { withAnimation(Self.glide) { reader.scrollTo(pile.id, anchor: .top) } }
            }
        case .more(let pile, let left):
            if !piles.isPouring {
                HomePileEnd(words: say("\(min(left, HomePiles.step))개 더 보기"), left: left > HomePiles.step ? left : nil, opens: false) {
                    taps += 1
                    piles.more(pile)
                }
            }
        case .all(let pile, let left):
            if !piles.isPouring {
                HomePileEnd(words: say("프로젝트에서 모두 보기"), left: left, opens: true) { pick(go, stand)(pile.project.map { .room($0) } ?? pick(.bench, .projects)) }
            }
        }
    }
}

/// 줄들이 어디쯤 있는지. 경계를 넘을 때만 바뀌어 구르는 동안 목록을 다시 그리지 않는다.
@Observable final class HomeSight {
    /// 쓰는 칸 밑으로 내려가 있는 줄.
    var below: Set<Int> = []
    /// 화면의 아래쪽 반에 있는 줄.
    @ObservationIgnored var low: Set<Int> = []
    /// 맨 위 줄이 위로 지나갔다.
    var hasPassed = false
}

private struct HomeSpot: ViewModifier {
    let id: Int
    let dock: CGFloat
    let sight: HomeSight
    /// 다른 화면에 다녀와도 줄의 자리는 그대로라 자리를 다시 재지 않는다. 그래서 적어 둔다.
    @State private var spot = Spot()

    private nonisolated struct Spot: Equatable { var isBelow = false, isLow = false }

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: Spot.self) { [dock] space in
                guard let seen = space.bounds(of: .scrollView(axis: .vertical)) else { return Spot() }
                // 보이는 자리는 쓰는 칸 위까지다
                return Spot(isBelow: space.size.height > seen.maxY + 14, isLow: -seen.minY > (seen.height + dock) * 0.55)
            } action: {
                spot = $0
                tell($0)
            }
            .onAppear { tell(spot) }
            .onDisappear { tell(Spot()) }
    }

    private func tell(_ spot: Spot) {
        if spot.isBelow != sight.below.contains(id) { if spot.isBelow { sight.below.insert(id) } else { sight.below.remove(id) } }
        if spot.isLow { sight.low.insert(id) } else { sight.low.remove(id) }
    }
}

/// 마지막 줄 아래의 숨. 알약이 떠 있으면 그만큼 더 올라온다.
private struct HomeRest: View {
    let sight: HomeSight

    var body: some View { Color.clear.frame(height: sight.below.isEmpty ? 30 : 56) }
}

/// 굴려서 잘린 윗줄을 바탕으로 녹인다.
private struct HomeFade: View {
    let sight: HomeSight

    var body: some View {
        LinearGradient(colors: [Tone.page, Tone.page.opacity(0)], startPoint: .top, endPoint: .bottom)
            .frame(height: 20)
            .opacity(sight.hasPassed ? 1 : 0)
            .animation(.easeOut(duration: 0.2), value: sight.hasPassed)
            .allowsHitTesting(false)
    }
}

/// 아래 탭 밑으로 비치며 지나가는 줄을 화면 맨 아래의 둥근 띠 앞에서 지운다.
struct HomeFoot: View {
    @Environment(\.screenFoot) private var foot

    var body: some View {
        VStack(spacing: 0) {
            Spacer(minLength: 0)
            LinearGradient(colors: [Tone.page.opacity(0), Tone.page], startPoint: .top, endPoint: .bottom).frame(height: 20)
            Tone.page.frame(height: foot)
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
    }
}

/// 아래로 가려진 줄이 있을 때 쓰는 칸 위에 뜨는 알약.
private struct HomeMore: View {
    let sight: HomeSight
    let isHidden: Bool
    let press: () -> Void

    var body: some View {
        let count = sight.below.count
        ZStack {
            if count > 0, !isHidden {
                Button(action: press) {
                    HStack(spacing: 5) {
                        Glyph(.bottom, 11, .semibold)
                        Text(say("\(count)개 더")).type(14, .semibold).contentTransition(.numericText(value: Double(count)))
                    }
                    .foregroundStyle(Tone.inverse)
                    .padding(.horizontal, 13)
                    .frame(height: 30)
                    .glass(Capsule(), tint: Tone.strong)
                    .shadow(color: .black.opacity(0.12), radius: 8, y: 3)
                    .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(say("아래에 일 \(count)개 더 있어요. 누르면 내려가요"))
                .transition(.scale(scale: 0.85).combined(with: .opacity))
            }
        }
        .padding(.bottom, 20)
        .animation(.spring(response: 0.32, dampingFraction: 0.78), value: count > 0 && !isHidden)
    }
}
