import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// AI 마다의 한도. Claude 가 먼저고 이번 주에 일을 많이 한 차례다. 잴 것이 없는 AI 는 보이지 않는다.
struct UsagePlans: View {
    let usage: Usage
    @Environment(Plop.self) private var plop

    var body: some View {
        let seats = UsageSeat.all(usage, plop.settings.engines.value?.all ?? [], plop.work.limit)
        Group {
            if usage.isOff {
                Blank(say("사용량을 읽지 않고 있어요"), .gauge)
            } else if seats.isEmpty {
                Blank(say("아직 읽어 온 사용량이 없어요"), .gauge, sub: say("AI 가 일을 하나 하고 나면 보여요."))
            } else {
                ForEach(seats) { SeatGroup(seat: $0) }.here("limits")
            }
        }
        .task { await plop.settings.engines.watch() }
    }
}

/// 사용량 화면에 보일 AI 하나.
nonisolated struct UsageSeat: Identifiable, Equatable {
    struct Bar: Identifiable, Equatable {
        let name: String
        let share: Double
        let line: String?
        var id: String { name }
    }

    let id: String
    let name: String
    let ai: AI
    var bars: [Bar] = []
    /// 쓸 수 없는 AI.
    var isOut = false
    /// 한도에 닿아 쉬고 있으면 언제 풀리는지.
    var rest: String?

    static func all(_ usage: Usage, _ engines: [PlopData.Engine], _ limit: Limit?) -> [UsageSeat] {
        var seats: [UsageSeat] = engines.map { UsageSeat(id: $0.id, name: $0.name, ai: $0.ai) }
        for plan in usage.plans where !seats.contains(where: { $0.id == plan.engine }) {
            seats.append(UsageSeat(id: plan.engine, name: plan.name, ai: plan.ai))
        }
        for i in seats.indices {
            let id = seats[i].id
            seats[i].fill(usage, engines.first { $0.id == id }, limit)
        }
        return seats.filter(\.hasNews).sorted { a, b in
            if (a.id == first) != (b.id == first) { return a.id == first }
            let one = usage.runs[a.id] ?? 0, two = usage.runs[b.id] ?? 0
            return one == two ? a.id < b.id : one > two
        }
    }

    private static let first = AI.claude.rawValue
    private var hasNews: Bool { !bars.isEmpty || isOut || rest != nil }

    private mutating func fill(_ usage: Usage, _ engine: PlopData.Engine?, _ limit: Limit?) {
        let plan = usage.plans.first { $0.engine == id }
        if let limit, limit.isHit, limit.engine == id { rest = limit.full }
        if engine?.isUsable == false {
            isOut = isMac
        } else if isMac, !Novel.models.isIn {
            bars = Self.short(plan, engine, rest == nil ? Self.nearly(id, usage, plan, limit) : nil)
        } else {
            bars = Self.full(plan, engine)
        }
    }

    /// Mac: 이번 주와 5시간 둘뿐이고, 풀리는 때와 곧 찬다는 말은 이번 주 아래에만 적는다.
    private static func short(_ plan: Usage.Plan?, _ engine: PlopData.Engine?, _ near: String?) -> [Bar] {
        guard let plan, plan.isGood, plan.kind == .sub else { return [] }
        let whole = plan.windows.filter { $0.group == nil }
        let week = whole.first { !$0.isShort }, five = whole.first(where: \.isShort)
        let line = [opens(plan, engine, week ?? five), near].compactMap(\.self).joined(separator: " · ")
        var bars: [Bar] = []
        if let week { bars.append(Bar(name: week.name, share: week.share, line: line.isEmpty ? nil : line)) }
        if let five { bars.append(Bar(name: five.name, share: five.share, line: nil)) }
        return bars
    }

    private static func opens(_ plan: Usage.Plan, _ engine: PlopData.Engine?, _ window: Usage.Window?) -> String? {
        if let back = plan.restsUntil ?? engine?.restsUntil { return say("\(Moment.weekday(back)) 다시 써요") }
        return window?.resets.map { Moment.opens($0) }
    }

    /// 아이폰: 모델만 따로 재는 것과 저만 한도에 닿은 모델까지.
    private static func full(_ plan: Usage.Plan?, _ engine: PlopData.Engine?) -> [Bar] {
        var bars: [Bar] = []
        for rank in 0...2 {
            for window in plan?.windows ?? [] where plan?.isGood == true && window.rank == rank {
                let often = window.isShort ? say("5시간마다 풀려요") : say("매주 풀려요")
                bars.append(Bar(name: window.title, share: window.share, line: window.resets.map { Moment.opens($0) } ?? often))
            }
        }
        for model in engine?.tired ?? [] {
            let name = model.id.capitalized
            guard !bars.contains(where: { $0.name == name }) else { continue }
            bars.append(Bar(name: name, share: 1, line: model.until.map { Moment.opens($0) } ?? say("곧 풀려요")))
        }
        return bars
    }

    private static func nearly(_ id: String, _ usage: Usage, _ plan: Usage.Plan?, _ limit: Limit?) -> String? {
        (usage.reach?.engine == id ? usage.reach?.text : nil) ?? plan?.line ?? (limit?.engine == id ? limit?.full : nil)
    }
}

nonisolated private extension Usage.Window {
    /// 몇 시간마다 차는 것인지. 하루를 넘는 이름에는 숫자가 없다.
    var isShort: Bool { name.first?.isNumber == true }
    /// 이번 주, 5시간, 모델 차례.
    var rank: Int { group != nil ? 2 : isShort ? 1 : 0 }

    /// 모델만 따로 재는 이번 주는 모델의 이름만 적는다.
    var title: String {
        guard let group else { return name }
        return isShort ? say("\(name) 한도 · \(group)") : group
    }
}

private struct SeatGroup: View {
    let seat: UsageSeat

    var body: some View {
        SettingGroup {
            Row(seat.name) { EngineDot(seat.ai.dot, side: pick(7, 8)).frame(width: pick(nil, PlopDesign.Mark.slot)).accessibilityHidden(true) } tail: {
                if seat.rest != nil { Text(say("한도에 닿았어요")).type(.sub, .semibold).foregroundStyle(Tone.strong) }
            }
            if seat.isOut { Row(say("쓸 수 없어요")) }
            ForEach(seat.bars) { WindowBar(bar: $0) }
            if let line = seat.rest {
                Text(line).type(pick(12, 13)).foregroundStyle(Tone.muted).lineLimit(pick(2, nil)).fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, Space.row).padding(.vertical, pick(12, 14))
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

private struct WindowBar: View {
    let bar: UsageSeat.Bar

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                Text(bar.name).type(.row, pick(.medium, .regular)).foregroundStyle(Tone.text)
                Spacer(minLength: Space.small)
                Text(bar.share, format: .percent.precision(.fractionLength(0))).type(pick(.row, .value), .semibold).foregroundStyle(pick(Tone.text, Tone.strong))
                    .monospacedDigit().contentTransition(.numericText(value: bar.share))
            }
            ShareBar(bar.share).padding(.top, pick(8, 12))
            if let line = bar.line { Text(line).type(pick(12, 13)).foregroundStyle(Tone.faint).lineLimit(pick(2, nil)).padding(.top, pick(8, 9)) }
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, pick(14, 15))
        .animation(Move.small, value: bar.share)
        .accessibilityElement(children: .combine)
    }
}

/// 0 에서 1 까지의 먹색 막대. 화면이 열리면 빈 데서 차오른다.
struct ShareBar: View {
    private let share: Double
    @State private var isFull = false
    @Environment(\.accessibilityReduceMotion) private var isStill

    init(_ share: Double) { self.share = min(1, max(0, share)) }

    var body: some View {
        Capsule().fill(Tone.well).frame(height: 6)
            .overlay {
                GeometryReader { space in
                    Capsule().fill(pick(Tone.text, Tone.strong))
                        .frame(width: share > 0 ? max(6, space.size.width * share) : 0)
                        .scaleEffect(x: isFull || isStill || isMac ? 1 : 0.001, anchor: .leading)
                }
            }
            .animation(isStill ? nil : Move.small, value: share)
            .task {
                guard !isFull else { return }
                withAnimation(isStill || isMac ? nil : .smooth(duration: 0.52)) { isFull = true }
            }
            .accessibilityHidden(true)
    }
}
