import PlopData
import PlopDesign
import SwiftUI

/// 어떻게 했는지: 지나온 단계, 누가 무엇을, 걸린 시간과 쓴 양, 근거, 처음부터 끝까지의 기록.
struct ProcessFace: View {
    let process: PlopData.Process
    /// 기록을 따로 남기지 않은 일이면 그 일의 화면이 기록을 대신한다. nil 이면 기록 줄을 두지 않는다.
    var job: Int?
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            let isPlanned = process.phases.first?.isPlan == true
            ForEach(process.phases) { PhaseRow(phase: $0, number: isPlanned ? $0.id : $0.id + 1) }
            if !process.changes.isEmpty { PairList(pairs: process.changes) }
            if !process.basis.isEmpty {
                VStack(alignment: .leading, spacing: 2) {
                    Text(say("무엇을 보고 확인했나")).type(.sub, .medium).foregroundStyle(Tone.muted)
                    ForEach(process.basis.indices, id: \.self) { Text(process.basis[$0]).type(.sub).foregroundStyle(Tone.muted) }
                }
            }
            if process.seconds != nil || process.tokens != nil { numbers }
            if !process.who.isEmpty { FlowRow(gap: 6, line: 6) { ForEach(process.who.prefix(3)) { worker($0) } } }
            if let door = process.log.map(Place.show) ?? job.map({ .job($0) }) {
                Button { go(door) } label: {
                    HStack(spacing: 4) {
                        Text(say("작업 기록 전체 보기")).type(.sub, .medium)
                        Glyph(.next, 10, .semibold)
                    }
                    .foregroundStyle(Tone.muted)
                    .frame(minHeight: 28)
                    .contentShape(Rectangle())
                }
                .buttonStyle(DimStyle())
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .transition(.opacity)
    }

    /// 걸린 시간과 쓴 양을 칸으로.
    private var numbers: some View {
        HStack(spacing: Space.small) {
            if let seconds = process.seconds { number(say("걸린 시간"), Moment.span(seconds)) }
            if let tokens = process.tokens { number(say("토큰"), tokens.formatted(.number.notation(.compactName))) }
        }
    }

    private func number(_ name: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).type(.tag, .regular).foregroundStyle(Tone.faint)
            Text(value).type(17, .semibold).monospacedDigit().foregroundStyle(Tone.strong).lineLimit(1).minimumScaleFactor(0.8)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(CardInk.fill, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .accessibilityElement(children: .combine)
    }

    private func worker(_ who: PlopData.Process.Who) -> some View {
        HStack(spacing: 5) {
            EngineDot(who.worker.ai.dot, side: 6)
            Text([who.worker.line, who.role].compactMap(\.self).joined(separator: " · ")).type(.tag, .regular).foregroundStyle(Tone.muted).lineLimit(1)
        }
        .padding(.horizontal, 9)
        .frame(minHeight: 24)
        .background(CardInk.fill, in: Capsule())
    }
}

/// 단계 하나와 그동안 남긴 말.
private struct PhaseRow: View {
    let phase: PlopData.Process.Phase
    let number: Int

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                Group {
                    // 계획은 일의 걸음이 아니라 번호가 없다
                    if phase.isPlan {
                        Circle().strokeBorder(Tone.faint, lineWidth: 1.2).frame(width: 6, height: 6)
                    } else {
                        Text("\(number)").type(.tag, .semibold).foregroundStyle(phase.isNow ? Tone.strong : Tone.faint).monospacedDigit()
                    }
                }
                .frame(width: 14, alignment: .leading)
                Text(phase.name).type(.value, .medium).foregroundStyle(Tone.strong).frame(maxWidth: .infinity, alignment: .leading)
                Text([phase.steps > 0 ? say("\(phase.steps)걸음") : nil, phase.took].compactMap(\.self).joined(separator: " · "))
                    .type(.tag, .regular).foregroundStyle(Tone.faint).monospacedDigit().fixedSize()
            }
            if let about = phase.about { Text(about).type(.sub).foregroundStyle(Tone.muted).padding(.leading, 22) }
            if !phase.notes.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(phase.notes) { note in
                        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                            Text(note.at ?? "").type(.tag, .regular).foregroundStyle(Tone.trace).monospacedDigit().frame(width: 38, alignment: .leading)
                            Text(note.text).type(.sub).foregroundStyle(Tone.faint)
                        }
                    }
                }
                .padding(.leading, 22)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// 바뀐 것: 앞의 것은 옅게, 뒤의 것은 또렷하게.
struct PairList: View {
    let pairs: [Report.Pair]

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            ForEach(pairs, id: \.self) { pair in
                VStack(alignment: .leading, spacing: 1) {
                    if let before = pair.before { Text(before).type(.sub).foregroundStyle(Tone.faint) }
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        if pair.before != nil { Glyph(.move, 11).foregroundStyle(Tone.faint) }
                        Text(pair.after).type(.sub, .medium).foregroundStyle(Tone.text)
                    }
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
