import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 첫 화면의 줄 하나: 하는 중인 스레드거나 내 차례. 끝난 일은 놓지 않는다.
struct HomeRow: Identifiable, Equatable {
    /// 물방울에서 나온 방울이 이 번호의 줄에 가서 앉는다.
    let id: Int
    let title: String
    let sub: String?
    let ai: AI?
    let mark: PlopData.Mark
    /// 얼마나 했는지(0~1). 걸음을 아직 짜는 중이면 없다.
    let part: Double?
    let turn: Turn?

    static let most = 6

    /// 하는 중인 것이 먼저, 그다음 내 차례. 한 스레드가 여럿을 물어도 한 줄이다.
    static func all(running: [Chat], turns: [Turn]) -> [HomeRow] {
        var seen = Set(turns.compactMap(\.thread))
        let going = running.filter { !seen.contains($0.id) }.map(HomeRow.init)
        seen = []
        return going + turns.map(HomeRow.init).filter { seen.insert($0.id).inserted }
    }

    private init(_ chat: Chat) {
        id = chat.id
        title = chat.title
        sub = chat.now ?? chat.line
        mark = chat.mark
        turn = nil
        let steps = chat.steps.flatMap { $0.inner.isEmpty ? [$0] : $0.inner }
        let now = steps.first { $0.state == .now }, done = steps.count { $0.state == .done }
        ai = chat.worker ?? (now ?? steps.first)?.worker?.ai
        part = steps.count > 1 ? (Double(done) + (now == nil ? 0 : 0.5)) / Double(steps.count) : nil
    }

    private init(_ turn: Turn) {
        // 스레드 없이 온 물음은 겹치지 않는 번호를 따로 만든다
        id = turn.thread ?? -1 - abs(turn.id.hashValue % 1_000_000)
        title = turn.title
        sub = turn.need.text
        ai = turn.ai
        mark = .mine
        part = nil
        self.turn = turn
    }
}

/// 작은 방울이 앉은 줄.
struct HomeLine: View {
    let row: HomeRow
    let isOpen: Bool
    let press: () -> Void
    @Environment(\.go) private var go

    var body: some View {
        Row(row.title, sub: row.sub, action: press) {
            WaterSeat(row.id).frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
        } tail: {
            HStack(spacing: Space.small) {
                if let part = row.part { HomeBar(part: part) }
                if let ai = row.ai { EngineDot(ai.dot, side: 7) }
                row.mark.sign
            }
        }
        .seenThroughWater("\(row.id)\(row.title)\(row.sub ?? "")", as: HomeGhost(row: row))
        .accessibilityHint(row.turn == nil ? say("스레드를 열어요") : say("답할 카드를 봐요"))
        .accessibilityAddTraits(isOpen ? .isSelected : [])
    }
}

/// 물방울이 위로 지나갈 때 물속에 비치는 줄의 모습.
private struct HomeGhost: View {
    let row: HomeRow

    var body: some View {
        Row(row.title, sub: row.sub) { Color.clear.frame(width: PlopDesign.Mark.slot, height: 1) } tail: { EmptyView() }
    }
}

/// 얼마나 했는지. 짧은 한 줄.
struct HomeBar: View {
    let part: Double

    var body: some View {
        Capsule().fill(Tone.line)
            .overlay(alignment: .leading) { Capsule().fill(Tone.muted).frame(width: max(4, 36 * part)) }
            .frame(width: 36, height: 3)
            .animation(Move.small, value: part)
            .accessibilityElement()
            .accessibilityLabel(say("진행"))
            .accessibilityValue(Text(part, format: .percent.precision(.fractionLength(0))))
    }
}

/// 내 차례가 있을 때의 개나리색 알약.
struct TurnPill: View {
    let count: Int
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 9) {
                Text(say("내 차례")).type(.body, .semibold)
                Text("\(count)")
                    .type(.sub, .bold)
                    .foregroundStyle(Tone.turnFill)
                    .padding(.horizontal, 6)
                    .frame(minWidth: 22, minHeight: 22)
                    .background(Tone.turnInk, in: Capsule())
                    .contentTransition(.numericText(value: Double(count)))
                Glyph(.next, 12, .semibold).opacity(0.7)
            }
            .foregroundStyle(Tone.turnInk)
            .padding(.leading, 20)
            .padding(.trailing, 16)
            .frame(minHeight: 46)
            .background(Tone.turnFill, in: .bubble)
            .contentShape(.bubble)
        }
        .buttonStyle(DimStyle())
        .seenThroughWater(count)
        .accessibilityElement()
        .accessibilityLabel(say("내 차례 \(count)개"))
        .accessibilityAddTraits(.isButton)
    }
}
