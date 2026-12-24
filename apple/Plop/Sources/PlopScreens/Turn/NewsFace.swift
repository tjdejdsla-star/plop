import PlopData
import PlopDesign
import SwiftUI

/// 소식에 실려 온 숫자와 목록: 큰 수, 막대, 통계, 줄, 묶음. 상자 없이 큰 숫자와 가는 선, 글자 무게로만 나눈다.
/// 제목은 카드의 글이 이미 말하므로 여기서는 적지 않는다.
struct NewsFace: View {
    let card: PlopData.Card
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let big = card.big { BigStat(stat: big) }
            if let meter = card.meter { MeterFace(meter: meter).padding(.top, 10) }
            if !card.stats.isEmpty { stats.padding(.top, 12) }
            if !card.rows.isEmpty { VStack(spacing: 0) { ForEach(card.rows.prefix(6)) { TimedLine(row: $0) } }.padding(.top, 14) }
            ForEach(Array(card.parts.prefix(6).enumerated()), id: \.offset) { place, part in
                PartFace(part: part).padding(.top, place > 0 || leads ? 22 : 2)
            }
            if let note = card.note { Text(note).type(.sub).foregroundStyle(CardInk.mute).padding(.top, card.parts.isEmpty ? 10 : 18) }
            if let door = card.door { WordButton(door.label, .next, step: .sub) { go(.show(Show(.page, door.page, name: card.title))) }.padding(.top, 8) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var leads: Bool { card.big != nil || card.meter != nil || !card.stats.isEmpty || !card.rows.isEmpty }

    private var stats: some View {
        HStack(alignment: .top, spacing: 0) {
            ForEach(card.stats.prefix(4)) { stat in
                VStack(alignment: .leading, spacing: 2) {
                    Text(stat.value + (stat.unit ?? "")).type(26, .light).foregroundStyle(Tone.strong).monospacedDigit()
                    Text(stat.label ?? "").type(.sub).foregroundStyle(CardInk.mute)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityElement(children: .combine)
            }
        }
    }
}

private struct BigStat: View {
    let stat: PlopData.Card.Stat

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 4) {
            Text(stat.value).type(52, .light).tracking(-2).monospacedDigit()
            if let unit = stat.unit { Text(unit).type(22, .light) }
            if let label = stat.label { Text(label).type(.value, .regular).foregroundStyle(CardInk.mute).padding(.leading, 6) }
        }
        .foregroundStyle(Tone.strong)
        .accessibilityElement(children: .combine)
    }
}

private struct MeterFace: View {
    let meter: PlopData.Card.Meter

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            GeometryReader { space in
                Capsule().fill(Tone.line)
                Capsule().fill(Tone.strong).frame(width: max(3, space.size.width * meter.share))
            }
            .frame(height: 3)
            if let note = meter.note ?? meter.label { Text(note).type(.sub).foregroundStyle(CardInk.mute) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityValue(Text(meter.share, format: .percent.precision(.fractionLength(0))))
    }
}

/// 때와 이름, 오른쪽에 작은 글. 위에 가는 선.
private struct TimedLine: View {
    let row: PlopData.Card.Row

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            if let time = row.time { Text(time).type(14, .regular).monospacedDigit().foregroundStyle(CardInk.mute).frame(width: 46, alignment: .leading) }
            Text(row.title).type(.value, .regular).foregroundStyle(Tone.strong).lineLimit(2)
            Spacer(minLength: 8)
            if let sub = row.sub ?? row.value { Text(sub).type(.sub).foregroundStyle(CardInk.mute).lineLimit(1) }
        }
        .padding(.vertical, 11)
        .overlay(alignment: .top) { Hairline() }
        .accessibilityElement(children: .combine)
    }
}

/// 작은 머리글과 그 아래의 글이나 줄. 묶음 사이는 여백으로만 나눈다.
private struct PartFace: View {
    let part: PlopData.Card.Part

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title = part.title { Text(title).type(.tag, .semibold).foregroundStyle(CardInk.mute).accessibilityAddTraits(.isHeader) }
            if let sub = part.sub { Text(sub).type(.sub).foregroundStyle(CardInk.dim).padding(.top, 2) }
            if !part.lines.isEmpty {
                VStack(alignment: .leading, spacing: 7) {
                    ForEach(part.lines.prefix(12).indices, id: \.self) { place in
                        Text(part.lines[place]).type(.value, .regular).lineSpacing(3).foregroundStyle(Tone.strong)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .padding(.top, 8)
            }
            if !part.rows.isEmpty { VStack(alignment: .leading, spacing: 11) { ForEach(part.rows.prefix(20)) { TaggedLine(row: $0) } }.padding(.top, 9) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct TaggedLine: View {
    let row: PlopData.Card.Row

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            if let tag = row.tag ?? row.time {
                Text(tag).type(13, .regular).monospacedDigit().foregroundStyle(CardInk.mute).lineLimit(1).minimumScaleFactor(0.85).frame(width: 64, alignment: .leading)
            }
            VStack(alignment: .leading, spacing: 2) {
                // 색을 쓰지 않으므로 눈여겨볼 줄은 굵기로 말한다
                Text(row.title).type(15, row.tone == .bad || row.tone == .warn ? .semibold : .regular).foregroundStyle(Tone.strong)
                    .fixedSize(horizontal: false, vertical: true)
                if let sub = row.sub { Text(sub).type(.sub).foregroundStyle(CardInk.mute).lineLimit(2) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let value = row.value { Text(value).type(.sub, .medium).foregroundStyle(Tone.strong).monospacedDigit() }
        }
        .accessibilityElement(children: .combine)
    }
}
