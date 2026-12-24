import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 며칠 동안 어디에 썼는지.
struct SpentPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var days = 7
    /// 마지막으로 보인 것. 날 수를 바꾸면 새것이 올 때까지 흐리게 두어 화면이 비었다 차지 않는다.
    @State private var seen: Spent?

    var body: some View {
        let shelf = plop.settings.spent(days: days)
        HStack {
            Chooser($days, [7, 30, 90].map { Choice($0, say("\($0)일")) })
            Spacer(minLength: 0)
        }
        .padding(.top, pick(0, 18))
        Loaded(shelf) { page($0) } wait: {
            if let seen { page(seen).opacity(0.5).allowsHitTesting(false) } else { Rows { SkeletonRows(4) } }
        }
        .onChange(of: shelf.value, initial: true) { if let new = shelf.value { seen = new } }
    }

    private func page(_ spent: Spent) -> some View {
        VStack(alignment: .leading, spacing: SettingGap.between) {
            if spent.runs == 0 {
                Blank(say("이 동안에는 쓴 양이 없어요"), .gauge)
            } else {
                // 날 수가 바뀌면 골라 둔 날도 놓는다
                DayBars(spent: spent, week: days == 7 ? plop.settings.usage?.week : nil).id(days)
                parts(say("모델마다"), spent.models) { _ in nil }
                parts(say("프로젝트마다"), spent.projects) { part in part.name.map { name in { go(.room(name)) } } }
            }
        }
    }

    private func parts(_ title: String, _ parts: [Spent.Part], open: @escaping (Spent.Part) -> (() -> Void)?) -> some View {
        SettingGroup(title) {
            ForEach(parts) { part in PartRow(part: part, open: open(part)) }
        }
    }
}

/// 모델이나 프로젝트 하나. 모두 가운데 얼마를 썼는지.
private struct PartRow: View {
    let part: Spent.Part
    let open: (() -> Void)?

    var body: some View {
        if let open { Button(action: open) { face }.buttonStyle(.plain) } else { face }
    }

    private var face: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: Space.small) {
                if let ai = part.ai { EngineDot(ai.dot) }
                Text(part.name ?? say("프로젝트 없음")).type(.row).foregroundStyle(Tone.text).lineLimit(1)
                Spacer(minLength: Space.small)
                Text(say("\(part.runs)번")).type(.sub).foregroundStyle(Tone.faint)
                Text(part.share, format: .percent.precision(.fractionLength(0))).type(.sub, .medium).foregroundStyle(Tone.strong)
                    .frame(minWidth: 36, alignment: .trailing)
            }
            ShareBar(part.share)
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, Space.medium)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// 날마다의 막대. 높이는 AI 가 읽고 쓴 양이다.
private struct DayBars: View {
    let spent: Spent
    let week: String?
    @State private var picked: Date?

    var body: some View {
        Card {
            VStack(alignment: .leading, spacing: Space.large) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(head).type(.head).foregroundStyle(Tone.strong)
                    if let line { Text(line).type(.sub).foregroundStyle(Tone.faint) }
                }
                HStack(alignment: .bottom, spacing: spent.days.count > 40 ? 1 : spent.days.count > 10 ? 3 : Space.small) {
                    ForEach(spent.days) { bar($0) }
                }
                .frame(height: 96, alignment: .bottom)
                if spent.days.count > 10 { ends }
            }
        }
    }

    private var day: Spent.Day? { spent.days.first { $0.date == picked } }
    private var head: String { day.map { say("AI 가 \($0.runs)번 일했어요") } ?? say("AI 가 \(spent.runs)번 일했어요") }
    private var line: String? { day.map { Moment.day($0.date) } ?? week }

    private func bar(_ day: Spent.Day) -> some View {
        let top = Double(max(spent.days.map(\.tokens).max() ?? 0, 1))
        return Button { picked = picked == day.date ? nil : day.date } label: {
            VStack(spacing: 6) {
                RoundedRectangle(cornerRadius: 3, style: .continuous)
                    .fill(picked == nil || picked == day.date ? Tone.strong : Tone.trace)
                    .frame(maxWidth: 30)
                    .frame(height: max(2, 70 * Double(day.tokens) / top))
                if spent.days.count <= 10 {
                    Text(day.date, format: .dateTime.weekday(.narrow)).type(.tag, .regular).foregroundStyle(Tone.faint)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Moment.day(day.date))
        .accessibilityValue(say("\(day.runs)번"))
    }

    private var ends: some View {
        HStack {
            Text(spent.days.first?.date ?? .now, format: .dateTime.month().day())
            Spacer()
            Text(spent.days.last?.date ?? .now, format: .dateTime.month().day())
        }
        .type(.tag, .regular)
        .foregroundStyle(Tone.faint)
    }
}
