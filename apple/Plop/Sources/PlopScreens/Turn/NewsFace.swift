import PlopData
import PlopDesign
import SwiftUI

/// 소식에 든 작은 카드: 큰 숫자, 줄, 막대, 나눈 묶음.
struct NewsFace: View {
    let card: PlopData.Card
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            if let title = card.title { Text(title).type(.row, .semibold).foregroundStyle(Tone.strong) }
            if let sub = card.sub { Text(sub).type(.sub).foregroundStyle(Tone.muted) }
            if let big = card.big { StatFace(stat: big, step: .number) }
            if !card.stats.isEmpty { FlowRow(gap: Space.wide, line: Space.small) { ForEach(card.stats) { StatFace(stat: $0, step: .head) } } }
            if let meter = card.meter { MeterFace(meter: meter) }
            rows(card.rows)
            ForEach(card.parts) { part in
                if let title = part.title { Text(title).type(.sub, .semibold).foregroundStyle(Tone.text).padding(.top, Space.tight) }
                if let sub = part.sub { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
                ForEach(part.lines.indices, id: \.self) { Text(part.lines[$0]).type(.sub).foregroundStyle(Tone.text) }
                rows(part.rows)
            }
            if let note = card.note { Text(note).type(.sub).foregroundStyle(Tone.faint) }
            if let door = card.door { WordButton(door.label, .next, step: .sub) { go(.show(Show(.page, door.page, name: card.title))) } }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Space.medium)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
    }

    private func rows(_ rows: [PlopData.Card.Row]) -> some View { ForEach(rows) { RowFace(row: $0) } }
}

private struct RowFace: View {
    let row: PlopData.Card.Row

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            if let time = row.time { Text(time).type(.sub).foregroundStyle(Tone.faint).monospacedDigit() }
            VStack(alignment: .leading, spacing: 1) {
                Text(row.title).type(.sub, isLoud ? .semibold : .regular).foregroundStyle(isLoud ? Tone.strong : Tone.text)
                if let sub = row.sub { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let tag = row.tag { Text(tag).type(.tag).foregroundStyle(Tone.muted) }
            if let value = row.value { Text(value).type(.sub, .medium).foregroundStyle(Tone.strong).monospacedDigit() }
        }
    }

    /// 색을 쓰지 않으므로 눈여겨볼 줄은 굵기로 말한다.
    private var isLoud: Bool { row.tone == .bad || row.tone == .warn }
}

private struct StatFace: View {
    let stat: PlopData.Card.Stat
    let step: TypeStep

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 2) {
                Text(stat.value).type(step, .semibold).foregroundStyle(Tone.strong)
                if let unit = stat.unit { Text(unit).type(.sub).foregroundStyle(Tone.muted) }
            }
            if let label = stat.label { Text(label).type(.sub).foregroundStyle(Tone.faint) }
        }
        .accessibilityElement(children: .combine)
    }
}

private struct MeterFace: View {
    let meter: PlopData.Card.Meter

    var body: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            HStack {
                if let label = meter.label { Text(label).type(.sub).foregroundStyle(Tone.muted) }
                Spacer(minLength: Space.small)
                if let note = meter.note { Text(note).type(.sub).foregroundStyle(Tone.faint) }
            }
            Capsule().fill(Tone.line)
                .frame(height: 5)
                .overlay { Capsule().fill(Tone.strong).scaleEffect(x: meter.share, anchor: .leading).clipShape(Capsule()) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityValue(Text(meter.share, format: .percent.precision(.fractionLength(0))))
    }
}
