import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 단계마다 무엇을 했는지. 끝난 일은 정리된 과정을, 하는 중이면 단계와 그때그때 남긴 말을 보인다.
struct JobSteps: View {
    let page: JobPage

    var body: some View {
        if let phases = page.process?.phases, !phases.isEmpty {
            block(count: phases.count) {
                ForEach(phases) { phase in
                    StepFold(
                        title: phase.name, note: phase.took, sign: phase.isNow ? .now : phase.isDone ? .done : .ahead, about: phase.about,
                        notes: phase.notes.map(\.text), isOpen: phase.isNow)
                }
            }
        } else if !page.job.steps.isEmpty {
            block(count: page.job.steps.count) {
                ForEach(Array(page.job.steps.enumerated()), id: \.element.id) { index, step in
                    StepFold(
                        title: step.title, note: nil, sign: step.state, about: step.error ?? step.why,
                        notes: page.notes.filter { $0.step == index }.map(\.text), isOpen: step.state == .now || step.state == .failed,
                        worker: step.worker == page.job.worker ? nil : step.worker)
                }
            }
        }
    }

    private func block(count: Int, @ViewBuilder _ content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionHead(say("단계"), count: count)
            VStack(alignment: .leading, spacing: 0) { content() }.padding(.vertical, 4).plate()
        }
    }
}

/// 단계 하나. 남긴 말이 있으면 눌러서 펼친다.
private struct StepFold: View {
    let title: String
    let note: String?
    let sign: Step.State
    let about: String?
    let notes: [String]
    var worker: Worker?
    @State private var isOpen: Bool

    init(title: String, note: String?, sign: Step.State, about: String?, notes: [String], isOpen: Bool, worker: Worker? = nil) {
        self.title = title
        self.note = note
        self.sign = sign
        self.about = about
        self.notes = notes
        self.worker = worker
        _isOpen = State(initialValue: isOpen)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if hasMore { Button { withAnimation(Move.small) { isOpen.toggle() } } label: { head }.buttonStyle(.plain) } else { head }
            if isOpen, hasMore {
                VStack(alignment: .leading, spacing: 6) {
                    if let about { Text(about).type(.sub).foregroundStyle(Tone.text) }
                    ForEach(Array(notes.enumerated()), id: \.offset) { _, words in Text(words).type(.sub).foregroundStyle(Tone.muted) }
                }
                .fixedSize(horizontal: false, vertical: true)
                .padding(.leading, Space.medium + PlopDesign.Mark.slot + 6)
                .padding(.trailing, Space.medium)
                .padding(.bottom, Space.medium)
                .transition(.opacity)
            }
        }
    }

    private var hasMore: Bool { about != nil || !notes.isEmpty }

    private var head: some View {
        HStack(spacing: 6) {
            StepSign(state: sign)
            Text(title).type(.row, sign == .now ? .semibold : .regular).foregroundStyle(sign == .ahead ? Tone.faint : Tone.strong).multilineTextAlignment(.leading)
            Spacer(minLength: Space.small)
            if let worker { EngineDot(worker.ai.dot, side: 7).accessibilityLabel(worker.line) }
            if let note { Text(note).type(.sub).foregroundStyle(Tone.faint) }
            if hasMore { Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 90 : 0)) }
        }
        .padding(.horizontal, Space.medium)
        .frame(minHeight: Extent.row)
        .contentShape(Rectangle())
    }
}

private struct StepSign: View {
    let state: Step.State

    var body: some View {
        ZStack {
            switch state {
            case .now: PlopDesign.Mark.running
            case .mine: PlopDesign.Mark.turn
            case .done: Glyph(.check, 11, .bold).foregroundStyle(Tone.muted).accessibilityLabel(say("끝남"))
            case .failed: Glyph(.close, 11, .bold).foregroundStyle(Tone.strong).accessibilityLabel(say("막힘"))
            case .ahead: PlopDesign.Mark.waiting
            }
        }
        .frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
    }
}

/// 걸린 시간과 쓴 양, 함께한 AI.
struct JobUsed: View {
    let process: PlopData.Process
    let used: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionHead(say("쓴 것"))
            VStack(alignment: .leading, spacing: 9) {
                if let seconds = process.seconds { pair(say("걸린 시간"), Moment.span(seconds)) }
                if let tokens = process.tokens { pair(say("읽고 쓴 양"), say("\(tokens.formatted(.number.notation(.compactName))) 토큰")) }
                ForEach(process.who) { one in
                    HStack(spacing: 7) {
                        EngineDot(one.worker.ai.dot, side: 7)
                        Text(one.worker.line).type(.sub).foregroundStyle(Tone.text)
                        Spacer(minLength: Space.small)
                        if let role = one.role { Text(role).type(.sub).foregroundStyle(Tone.faint) }
                    }
                }
                ForEach(process.basis, id: \.self) { line in Hint(line, .check) }
            }
            .padding(Space.medium + 2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .plate()
        }
    }

    private func pair(_ name: String, _ value: String) -> some View {
        HStack {
            Text(name).type(.sub).foregroundStyle(Tone.muted)
            Spacer(minLength: Space.small)
            Text(value).type(.sub, .medium).foregroundStyle(Tone.strong)
        }
    }
}
