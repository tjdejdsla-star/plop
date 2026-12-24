import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 같은 일을 여러 AI 가 따로 하는 중. AI 마다 한 줄이고, 끝난 것은 먼저 열어 볼 수 있다.
struct RaceCard: View {
    let race: Item.Race
    let plop: Plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 4) {
                Text(race.title).type(.ask).foregroundStyle(Tone.strong).lineLimit(2)
                Text(say("\(race.lanes.count)곳에서 따로 하고 있어요. 다 끝나면 견줘 보고 골라요")).type(.aside).foregroundStyle(Tone.faint)
            }
            .padding(.horizontal, 18)
            .padding(.top, 16)
            VStack(spacing: 0) {
                ForEach(race.lanes) { lane in
                    Row(lane.name, sub: words(lane), action: { open(lane) }) { sign(lane) } tail: {
                        if let ai = lane.ai { EngineDot(ai.dot, side: 7).accessibilityHidden(true) }
                    }
                    .heldMenu { groups(lane) }
                }
            }
            .padding(.horizontal, 6)
            .padding(.vertical, Space.small)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .askPlate(round: pick(16, 22))
    }

    private func open(_ lane: Item.Race.Lane) { go(lane.state == .done ? .result(lane.job) : .job(lane.job)) }

    @ViewBuilder private func sign(_ lane: Item.Race.Lane) -> some View {
        switch lane.state {
        case .waiting: PlopDesign.Mark.waiting
        case .going: PlopDesign.Mark.running
        case .mine: PlopDesign.Mark.turn
        case .done: Glyph(.check, 12, .semibold).foregroundStyle(Tone.strong).frame(width: PlopDesign.Mark.slot).accessibilityLabel(say("끝남"))
        case .failed: Glyph(.info, 13, .medium).foregroundStyle(Tone.strong).frame(width: PlopDesign.Mark.slot).accessibilityLabel(say("멈춤"))
        }
    }

    private func words(_ lane: Item.Race.Lane) -> String {
        if let line = lane.line, line != race.title { return line }
        return switch lane.state {
        case .waiting: say("차례를 기다려요")
        case .going: say("하고 있어요")
        case .mine: say("답을 기다려요")
        case .done: say("다 했어요")
        case .failed: say("끝내지 못했어요")
        }
    }

    private func groups(_ lane: Item.Race.Lane) -> [[MenuItem]] {
        var first = [MenuItem(lane.state == .done ? say("결과 보기") : say("과정 보기"), .steps) { open(lane) }]
        if !lane.isOver { first.append(MenuItem(say("이 AI 만 멈추기"), .stop) { plop.cancel(job: lane.job) }) }
        return race.going.isEmpty ? [first] : [first, [MenuItem(say("견주기 멈추기"), .close) { plop.cancel(race: race.going) }]]
    }
}
