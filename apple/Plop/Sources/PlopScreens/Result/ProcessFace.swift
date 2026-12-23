import PlopData
import PlopDesign
import SwiftUI

/// 어떻게 했는지: 지나온 단계, 누가 무엇을, 걸린 시간과 쓴 양, 근거, 처음부터 끝까지의 기록.
struct ProcessFace: View {
    let process: PlopData.Process
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            if !process.phases.isEmpty {
                VStack(alignment: .leading, spacing: Space.small) { ForEach(process.phases) { PhaseRow(phase: $0) } }
            }
            if !process.changes.isEmpty { PairList(pairs: process.changes) }
            if !process.basis.isEmpty {
                VStack(alignment: .leading, spacing: 2) {
                    Text(say("무엇을 보고 확인했나")).type(.sub, .medium).foregroundStyle(Tone.muted)
                    ForEach(process.basis.indices, id: \.self) { Text(process.basis[$0]).type(.sub).foregroundStyle(Tone.text) }
                }
            }
            if !process.who.isEmpty || process.seconds != nil || process.tokens != nil { numbers }
            if let log = process.log { WordButton(say("작업 기록 전체 보기"), .next, step: .sub) { go(.show(log)) } }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .transition(.opacity)
    }

    private var numbers: some View {
        FlowRow(gap: Space.large, line: Space.tight) {
            ForEach(process.who) { who in
                HStack(spacing: 6) {
                    EngineDot(who.worker.ai.dot, side: 7)
                    Text([who.role, who.worker.line].compactMap(\.self).joined(separator: " · "))
                }
            }
            if let seconds = process.seconds { Text(Moment.span(seconds)) }
            if let tokens = process.tokens { Text(say("토큰 \(tokens.formatted(.number.notation(.compactName)))")) }
        }
        .type(.sub)
        .foregroundStyle(Tone.faint)
    }
}

/// 단계 하나. 남긴 말이 있으면 눌러서 펼친다.
private struct PhaseRow: View {
    let phase: PlopData.Process.Phase
    @State private var open = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            Button { withAnimation(Move.small) { open.toggle() } } label: { face }
                .buttonStyle(DimStyle())
                .disabled(phase.notes.isEmpty)
            if open { notes }
        }
    }

    private var face: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            ZStack {
                if phase.isNow { PlopDesign.Mark.running } else if phase.isDone { Glyph(.check, 10, .semibold).foregroundStyle(Tone.muted) } else {
                    Circle().fill(Tone.trace).frame(width: 5, height: 5)
                }
            }
            .frame(width: 14, height: 12)
            VStack(alignment: .leading, spacing: 1) {
                Text(phase.name).type(.sub, .medium).foregroundStyle(phase.isDone || phase.isNow ? Tone.text : Tone.faint)
                if let about = phase.about { Text(about).type(.sub).foregroundStyle(Tone.faint) }
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            if let took = phase.took { Text(took).type(.sub).foregroundStyle(Tone.faint) }
        }
        .contentShape(Rectangle())
    }

    private var notes: some View {
        VStack(alignment: .leading, spacing: 2) {
            ForEach(phase.notes) { note in
                HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                    if let at = note.at { Text(at).type(.tag, .regular).foregroundStyle(Tone.faint).monospacedDigit() }
                    Text(note.text).type(.sub).foregroundStyle(Tone.muted)
                }
            }
        }
        .padding(.leading, 14 + Space.small)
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
