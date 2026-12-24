import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 얼마나 썼고 언제 다시 차나. 한 겹 아래에 쓴 양이 있다.
struct UsagePage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        if at == "/spent" { SettingPage(say("쓴 양")) { SpentPart() } } else { UsageHome() }
    }
}

private struct UsageHome: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingPage(Place.Setting.usage.title) {
            if let usage = plop.settings.usage {
                plans(usage)
                #if os(macOS)
                WeekBars(days: usage.days)
                #endif
                if !plop.settings.redo.isEmpty { RedoGroup(all: plop.settings.redo) }
                if Novel.folds.isIn {
                    SettingFold(holding: ["read"]) {
                        SettingGroup {
                            Row(say("쓴 양"), opens: true, action: { go(.settings(.usage, at: "/spent")) })
                            SwitchRow(
                                say("사용량 읽어 오기"), Binding { !usage.isOff } set: { plop.readUsage($0) }, sub: say("끄면 한도에 닿기 전에 알 수 없어요")
                            )
                            .here("read")
                        }
                    }
                }
            } else {
                Rows { SkeletonRows(4) }.padding(.top, SettingGap.plain)
            }
        } tail: {
            #if os(macOS)
            SheetTool(.retry, 13, say("새로 고침")) { plop.refreshUsage() }.frame(height: 22)
            #else
            BarButton(.retry, say("새로 고침")) { plop.refreshUsage() }
            #endif
        }
    }

    @ViewBuilder private func plans(_ usage: Usage) -> some View {
        // 값을 모르는 AI 는 보이지 않는다
        let seen = usage.plans.filter { !$0.windows.isEmpty || $0.cost != nil }
        if usage.isOff {
            Blank(say("사용량을 읽지 않고 있어요"), .gauge)
        } else if seen.isEmpty {
            Blank(say("아직 읽어 온 사용량이 없어요"), .gauge, sub: say("AI 가 일을 하나 하고 나면 보여요."))
        } else {
            ForEach(seen) { plan in PlanGroup(plan: plan, reach: usage.reach?.ai == plan.ai ? usage.reach?.text : nil) }.here("limits")
        }
    }
}

/// AI 하나의 한도들. 첫 줄이 이름이고 그 아래가 이번 주, 5시간, 모델 차례다.
private struct PlanGroup: View {
    let plan: Usage.Plan
    let reach: String?

    var body: some View {
        SettingGroup {
            Row(plan.name) { EngineDot(plan.ai.dot, side: pick(7, 8)).frame(width: pick(nil, PlopDesign.Mark.slot)).accessibilityHidden(true) } tail: {
                if isFull { Text(say("한도에 닿았어요")).type(.sub, .semibold).foregroundStyle(Tone.strong) }
            }
            ForEach(windows) { WindowBar(window: $0) }
            if let cost = plan.cost { Row(say("이번 달"), note: cost.formatted(.currency(code: "USD"))) }
            if let line = reach ?? plan.line {
                Text(line).type(pick(12, 13)).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, Space.row).padding(.vertical, pick(12, 14))
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private var isFull: Bool { plan.windows.contains { $0.group == nil && $0.share >= 1 } }

    private var windows: [Usage.Window] {
        plan.windows.enumerated().sorted { (rank($0.element), $0.offset) < (rank($1.element), $1.offset) }.map(\.element)
    }

    /// 묶음이 없는 것 가운데 5시간이 아닌 것이 이번 주다.
    private func rank(_ window: Usage.Window) -> Int { window.group != nil ? 2 : window.isShort ? 1 : 0 }
}

private extension Usage.Window {
    /// 몇 시간마다 차는 것인지. 하루를 넘는 이름에는 숫자가 없다.
    var isShort: Bool { name.first?.isNumber == true }
}

private struct WindowBar: View {
    let window: Usage.Window

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                Text(name).type(.row, pick(.medium, .regular)).foregroundStyle(Tone.text)
                Spacer(minLength: Space.small)
                Text(window.share, format: .percent.precision(.fractionLength(0))).type(.value, .semibold).foregroundStyle(Tone.strong).monospacedDigit()
            }
            ShareBar(window.share).padding(.top, pick(8, 12)).padding(.bottom, pick(8, 9))
            Text(line).type(pick(12, 13)).foregroundStyle(Tone.faint)
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, pick(14, 15))
        .accessibilityElement(children: .combine)
    }

    /// 모델만 따로 재는 이번 주는 모델의 이름만 적는다.
    private var name: String {
        guard let group = window.group else { return window.name }
        return window.isShort ? say("\(window.name) 한도 · \(group)") : group
    }

    private var line: String {
        let opens = window.resets.map { Moment.opens($0) } ?? (window.isShort ? say("5시간마다 풀려요") : say("매주 풀려요"))
        return [window.share < 1 ? window.forecast : nil, opens].compactMap(\.self).joined(separator: " · ")
    }
}

/// 0 에서 1 까지의 먹색 막대.
struct ShareBar: View {
    private let share: Double

    init(_ share: Double) { self.share = min(1, max(0, share)) }

    var body: some View {
        Capsule().fill(Tone.well).frame(height: 6)
            .overlay {
                GeometryReader { space in
                    Capsule().fill(pick(Tone.text, Tone.strong)).frame(width: share > 0 ? max(6, space.size.width * share) : 0)
                }
            }
            .animation(Move.small, value: share)
            .accessibilityHidden(true)
    }
}

#if os(macOS)
/// 최근 이레 동안 끝난 일의 수.
private struct WeekBars: View {
    let days: [Int]

    var body: some View {
        let days = days.suffix(7), top = max(1, days.max() ?? 1), total = days.reduce(0, +)
        if total > 0 {
            SettingGroup(say("최근 7일 끝난 일")) {
                HStack(alignment: .bottom, spacing: 0) {
                    ForEach(Array(days.enumerated()), id: \.offset) { i, count in
                        VStack(spacing: 6) {
                            RoundedRectangle(cornerRadius: 3, style: .continuous)
                                .fill(i == days.count - 1 ? Tone.strong : Tone.muted.opacity(0.35))
                                .frame(width: 18, height: max(3, 56 * CGFloat(count) / CGFloat(top)))
                            Text(Self.day(back: days.count - 1 - i)).type(12).foregroundStyle(Tone.faint)
                        }
                        .frame(maxWidth: .infinity)
                        .help(say("\(count)개"))
                        .accessibilityElement(children: .combine)
                        .accessibilityValue(say("\(count)개"))
                    }
                }
                .frame(height: 84, alignment: .bottom)
                .padding(.horizontal, Space.row)
                .padding(.vertical, 14)
            } tail: {
                Text("\(total)").type(12).foregroundStyle(Tone.faint)
            }
        }
    }

    private static func day(back: Int) -> String {
        let day = Calendar.current.date(byAdding: .day, value: -back, to: .now) ?? .now
        return Calendar.current.veryShortWeekdaySymbols[Calendar.current.component(.weekday, from: day) - 1]
    }
}
#endif

/// 한도 때문에 다른 AI 가 대신 한 일들. 넷이 넘으면 셋만 보인다.
private struct RedoGroup: View {
    let all: [Redo]
    @Environment(Plop.self) private var plop
    @State private var showsAll = false

    var body: some View {
        SettingGroup(say("되풀이하는 일")) {
            ForEach(showsAll ? all : Array(all.prefix(3))) { redo in
                Row(redo.title, sub: redo.did.map { say("\($0) 가 대신 했어요") }) { EmptyView() } tail: {
                    if redo.isReady {
                        GlassButton(say("다시 하기"), nil, .main, size: .small) { plop.redo(redo.id, again: true) }
                    } else {
                        Text(redo.when.map { say("\($0)에 풀려요") } ?? say("아직 한도 안")).type(.sub).foregroundStyle(Tone.faint).lineLimit(1)
                    }
                }
            }
            if all.count > 3 {
                Row(showsAll ? say("접기") : say("모두 보기"), note: showsAll ? nil : say("\(all.count)개"), action: { withAnimation(Move.small) { showsAll.toggle() } }) {
                    EmptyView()
                } tail: { Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(showsAll ? 180 : 0)) }
            }
        } tail: {
            WordButton(say("모두 두기"), step: .sub) { for redo in all { plop.redo(redo.id, again: false) } }
        }
        .here("redo")
    }
}

nonisolated extension SettingItem {
    static var usage: [SettingItem] {
        [
            SettingItem(.usage, at: "limits", say("AI 마다의 한도"), say("5시간 이번 주 남은 양 다시 차는 때 리셋 구독")),
            SettingItem(.usage, at: "redo", say("되풀이하는 일"), say("다시 하기 다른 AI 한도 대신 한 일")),
            SettingItem(.usage, at: "read", say("사용량 읽어 오기"), say("끄기 켜기 새로 고침")),
            SettingItem(.usage, at: "/spent", say("쓴 양"), say("날마다 모델 프로젝트 통계 토큰 그래프")),
        ]
    }
}

#Preview { SettingView(.usage).furnished(by: .sample) }
