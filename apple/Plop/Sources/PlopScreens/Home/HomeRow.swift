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

    fileprivate init(_ chat: Chat) {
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

    fileprivate init(_ turn: Turn) {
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

/// 첫 화면에 놓을 줄들.
struct HomeRows: Equatable {
    private(set) var shown: [HomeRow] = []
    /// 자리가 없어 여기에 놓지 못한 것.
    private(set) var more = 0
    /// 작은 방울이 앉을 줄.
    private(set) var going: [Int] = []

    /// 내 답을 기다리느라 멈춘 것이 먼저, 그다음 하는 중인 것. 한 스레드가 여럿을 물어도 한 줄이다.
    /// 내 차례가 많아도 하는 중인 것이 밀려나지 않는다: 내 차례 화면이 따로 있다.
    /// most 는 놓을 수 있는 줄 수(HomeFit.most).
    init(running: [Chat], turns: [Turn], most: Int) {
        let asking = Set(turns.compactMap(\.thread))
        var seen: Set<Int> = []
        let mine = turns.map(HomeRow.init).filter { seen.insert($0.id).inserted }
        let run = running.filter { !asking.contains($0.id) }.map(HomeRow.init)
        // 하나만 남으면 "1개 더" 대신 그 줄을 놓는다
        let most = mine.count + run.count == most + 1 ? most + 1 : most
        let few = Array(mine.prefix(max(most / 3, most - run.count))), rest = Array(run.prefix(most - min(most, few.count)))
        shown = few + rest
        more = mine.count + run.count - shown.count
        going = rest.map(\.id)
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
            ZStack { if row.turn == nil { WaterSeat(row.id) } else { PlopDesign.Mark.turn } }.frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
                .padding(.trailing, Space.tight)
        } tail: {
            HStack(spacing: Space.small) {
                if let part = row.part { HomePart(part: part) }
                if let ai = row.ai { EngineDot(ai.dot, side: 7) }
                if row.turn == nil { row.mark.sign }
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
struct HomePart: View {
    let part: Double

    var body: some View {
        Capsule().fill(Tone.line)
            .overlay(alignment: .leading) { Capsule().fill(Tone.text).frame(width: max(4, 40 * part)) }
            .frame(width: 40, height: 3)
            .animation(Move.small, value: part)
            .accessibilityElement()
            .accessibilityLabel(say("진행"))
            .accessibilityValue(Text(part, format: .percent.precision(.fractionLength(0))))
    }
}

/// 내 차례가 있을 때의 개나리색 알약.
struct HomePill: View {
    let count: Int
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 10) {
                Text(say("내 차례")).type(.row, .semibold)
                Text("\(count)")
                    .type(.tag, .semibold)
                    .monospacedDigit()
                    .foregroundStyle(Tone.turnFill)
                    .padding(.horizontal, 7)
                    .frame(minWidth: 22, minHeight: 22)
                    .background(Tone.turnInk, in: Capsule())
                    .contentTransition(.numericText(value: Double(count)))
                Glyph(.next, 13, .semibold).opacity(0.65)
            }
            .foregroundStyle(Tone.turnInk)
            .padding(.leading, 20)
            .padding(.trailing, 12)
            .frame(minHeight: 48)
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
