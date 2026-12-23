import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창 아래: 지금 도는 일과 새 결과, 이어짐, 가장 많이 쓴 한도.
struct StatusLine: View {
    let studio: Studio
    @Environment(Plop.self) private var plop

    var body: some View {
        // 누르면 나오는 목록과 같은 수를 센다
        let counts = plop.threads.board.counts
        let working = counts[.working] ?? 0, fresh = counts[.fresh] ?? 0
        HStack(spacing: 2) {
            if working > 0 { item(say("하는 중 \(working)")) { filter(.working) } }
            if fresh > 0 { item(say("새 결과 \(fresh)")) { filter(.fresh) } }
            ScreenMark()
            Spacer(minLength: Space.medium)
            if let most = plop.settings.usage?.most { usage(most) }
            reach
        }
        .padding(.leading, Extent.rail - Space.small)
        .padding(.trailing, Space.small)
        .frame(height: 26)
    }

    private func filter(_ filter: Bench.Filter) {
        plop.threads.board.showAll()
        plop.threads.board.filter = filter
        studio.go(.bench)
    }

    private func usage(_ most: Usage.Most) -> some View {
        Button { studio.go(.settings(.usage)) } label: {
            HStack(spacing: 5) {
                EngineDot(most.ai.dot, side: 6)
                Text("\(most.ai.name) \(most.name) \(Int((most.share * 100).rounded()))%").type(.tag, .regular).monospacedDigit()
            }
            .statusFace()
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("\(most.ai.name) \(most.name) 한도를 \(Int((most.share * 100).rounded()))% 썼어요"))
        .help(plop.settings.usage?.lines ?? "")
    }

    private var reach: some View {
        item(plop.reach.words, tip: say("다시 잇기")) { plop.wake(isNewPath: true) }
    }

    private func item(_ words: String, tip: String? = nil, _ act: @escaping () -> Void) -> some View {
        Button(action: act) { Text(words).type(.tag, .regular).monospacedDigit().statusFace() }
            .buttonStyle(.plain)
            .help(tip ?? "")
    }
}

private extension View {
    func statusFace() -> some View {
        foregroundStyle(Tone.faint)
            .lineLimit(1)
            .padding(.horizontal, Space.small)
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
    }
}

private extension Plop.Reach {
    var words: String {
        switch self {
        case .joining: say("연결하는 중")
        case .live: say("연결됨")
        case .away: say("plop 에 닿지 않아요")
        case .unpaired: say("이어져 있지 않아요")
        }
    }
}

extension Usage {
    struct Most {
        let ai: AI
        let name: String
        let share: Double
    }

    /// 가장 많이 찬 한도.
    var most: Most? {
        guard !isOff else { return nil }
        return plans.flatMap { plan in plan.windows.map { Most(ai: plan.ai, name: $0.name, share: $0.share) } }.max { $0.share < $1.share }
    }

    /// AI 마다 한 줄씩.
    var lines: String {
        plans.filter { !$0.windows.isEmpty }
            .map { plan in "\(plan.name): " + plan.windows.map { "\($0.name) \(Int(($0.share * 100).rounded()))%" }.joined(separator: ", ") }
            .joined(separator: "\n")
    }
}
