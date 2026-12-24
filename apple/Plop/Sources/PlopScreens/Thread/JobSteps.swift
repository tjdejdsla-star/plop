import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 단계 하나를 그릴 만큼만 추린 것. 하는 중인 일의 단계와 끝난 일의 과정이 같은 줄로 보인다.
private struct Stage: Identifiable {
    var id: Int
    var title: String
    var state: Step.State
    /// 오른쪽의 작은 글: 맡은 AI 나 걸린 시간.
    var meta: String?
    var error: String?
    var about: String?
    var inner: [Step] = []
    var notes: [Note] = []
    /// AI 를 바꿀 수 있는 단계면 그 일의 번호.
    var job: Int?
    var worker: Worker?

    struct Note: Identifiable {
        var id: Int
        var at: String?
        var text: String
    }

    static func list(_ page: JobPage) -> [Stage] {
        if let phases = page.process?.phases, !phases.isEmpty {
            return phases.map { phase in
                Stage(
                    id: phase.id, title: phase.name, state: phase.isNow ? .now : phase.isDone ? .done : .ahead, meta: phase.took, about: phase.about,
                    notes: phase.notes.map { Note(id: $0.id, at: $0.at, text: $0.text) })
            }
        }
        let steps = page.job.steps
        let now = steps.firstIndex { [.now, .mine, .failed].contains($0.state) } ?? steps.firstIndex { $0.state == .ahead } ?? steps.count - 1
        return steps.enumerated().map { index, step in
            let worker = step.worker ?? page.job.worker
            return Stage(
                id: index, title: step.title, state: step.state, meta: worker?.whole, error: step.error, about: step.why, inner: step.inner,
                notes: page.notes.filter { ($0.step ?? now) == index }.map { Note(id: $0.id, at: $0.at.map(Moment.clock), text: $0.text) },
                job: step.canEdit ? step.job : nil, worker: worker)
        }
    }
}

/// 어디까지 왔는지의 막대와, 단계마다 무엇을 했는지.
struct JobSteps: View {
    let page: JobPage
    let plop: Plop

    var body: some View {
        let stages = Stage.list(page)
        if stages.isEmpty {
            if let waiting { Text(waiting).type(.value).foregroundStyle(Tone.faint).padding(.top, 24) }
        } else {
            if page.finish == nil { bar(stages).padding(.top, 22) }
            VStack(alignment: .leading, spacing: 0) {
                ForEach(stages) { stage in StageRow(stage: stage, now: now, plop: plop) }
            }
            .padding(.top, 8)
        }
    }

    private var now: String? { if case .working(let now) = page.job.phase { now } else { nil } }

    /// 단계가 아직 없을 때의 한마디.
    private var waiting: String? {
        switch page.job.phase {
        case .sorting: say("계획 작성 중")
        case .waiting(let why): why ?? say("시작 대기")
        case .working(let now): now ?? say("계획 작성 중")
        case .asking: say("확인 대기")
        case .failed, .done, .canceled: nil
        }
    }

    private func bar(_ stages: [Stage]) -> some View {
        let done = stages.count { $0.state == .done }
        let current = stages.first { [.now, .mine, .failed].contains($0.state) } ?? stages.first { $0.state == .ahead }
        return VStack(alignment: .leading, spacing: 12) {
            Steps(done: done, of: stages.count, now: page.job.phase.isOver ? .none : page.job.phase == .asking ? .still : .moving, height: 4)
            HStack(spacing: Space.small) {
                Text(current?.title ?? (page.job.phase.isOver ? say("완료") : say("마무리 중"))).type(.sub, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                Spacer(minLength: 6)
                Text(verbatim: "\(min(done + 1, stages.count)) / \(stages.count)").type(.aside).foregroundStyle(Tone.faint)
            }
            Hairline()
        }
    }
}

/// 단계 하나. 누르면 그 안에서 한 것이 펼쳐진다.
private struct StageRow: View {
    let stage: Stage
    let now: String?
    let plop: Plop
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.small) {
                Button { withAnimation(Move.small) { isOpen.toggle() } } label: { head }
                    .buttonStyle(.plain)
                    .accessibilityElement(children: .combine)
                    .accessibilityValue([word, stage.meta, isOpen ? say("펼침") : say("접힘")].compactMap(\.self).joined(separator: ", "))
                if let seat { StageSeat(job: seat, worker: stage.worker, plop: plop) }
            }
            if isOpen { StageInside(stage: stage, now: now).padding(.leading, 28).padding(.bottom, 8).transition(.opacity) }
        }
    }

    private var head: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            StageSign(state: stage.state).frame(width: 16)
            VStack(alignment: .leading, spacing: 3) {
                Text(stage.title).type(.plain, isNow ? .semibold : .regular).foregroundStyle(stage.state == .ahead ? Tone.faint : Tone.strong)
                if isNow, !isOpen, let line = stage.error ?? stage.notes.last?.text ?? now { Text(line).lineSpacing(0).type(.sub).foregroundStyle(Tone.faint).transition(.opacity) }
            }
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            if seat == nil, let meta = stage.meta {
                Text(meta).type(.tag, .regular).foregroundStyle(isNow ? Tone.muted : stage.state == .ahead ? Tone.trace : Tone.faint).lineLimit(1).layoutPriority(1)
            }
            Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
        }
        .padding(.vertical, 10)
        .contentShape(Rectangle())
    }

    private var isNow: Bool { [.now, .mine, .failed].contains(stage.state) }

    /// AI 를 바꿀 수 있는 단계의 일 번호.
    private var seat: Int? { Novel.job.isIn ? stage.job : nil }

    private var word: String {
        switch stage.state {
        case .done: say("끝남")
        case .now: say("지금 하는 중")
        case .mine: say("내 차례")
        case .failed: say("막힘")
        case .ahead: say("남음")
        }
    }
}

private struct StageSign: View {
    let state: Step.State
    var isSmall = false

    var body: some View {
        switch state {
        case .done: Glyph(.check, isSmall ? 10 : 12.5, .semibold).foregroundStyle(Tone.muted)
        // 도는 고리의 칸은 글보다 커서 줄을 밀지 않게 겹쳐 둔다
        case .now: Color.clear.frame(width: 10, height: 10).overlay { PlopDesign.Mark.running }
        case .mine: Circle().fill(Tone.turn).frame(width: 8, height: 8)
        case .failed: Glyph(.close, isSmall ? 9 : 11, .bold).foregroundStyle(Tone.strong)
        case .ahead: Circle().strokeBorder(Tone.trace, lineWidth: isSmall ? 1.1 : 1.3).frame(width: isSmall ? 5.5 : 7, height: isSmall ? 5.5 : 7)
        }
    }
}

/// 펼친 단계의 속: 막힌 까닭, 한 것, 작은 걸음, 그때그때 남긴 말.
private struct StageInside: View {
    let stage: Stage
    let now: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let error = stage.error {
                Text(say("멈춤 · \(error)")).type(.sub, .semibold).foregroundStyle(Tone.strong)
                    .padding(.horizontal, 9).padding(.vertical, 7)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Tone.deep, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
            if let about = stage.about {
                Text(about).type(.sub, .medium).foregroundStyle(Tone.strong)
                if !stage.inner.isEmpty || !stage.notes.isEmpty { Hairline() }
            }
            ForEach(stage.inner) { step in
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    StageSign(state: step.state, isSmall: true).frame(width: 12)
                    Text(step.title).type(.sub, step.state == .now ? .medium : .regular).foregroundStyle(step.state == .ahead ? Tone.faint : Tone.muted)
                }
            }
            if !stage.inner.isEmpty, !stage.notes.isEmpty { Hairline() }
            ForEach(stage.notes) { LogRow(at: $0.at, text: $0.text) }
            if stage.notes.isEmpty, stage.state == .now, let now { Text(now).type(.sub).foregroundStyle(Tone.muted) } else if isBare { Text(empty).type(.sub).foregroundStyle(Tone.faint) }
        }
        .textSelection(.enabled)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private var isBare: Bool { stage.error == nil && stage.about == nil && stage.inner.isEmpty && stage.notes.isEmpty }

    private var empty: String {
        switch stage.state {
        case .ahead: say("이전 단계 대기")
        case .done: say("단계 완료")
        default: say("아직 남은 기록이 없어요")
        }
    }
}

/// 때와 한 줄.
struct LogRow: View {
    let at: String?
    let text: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            if let at { Text(at).type(.tag, .regular).monospacedDigit().foregroundStyle(Tone.trace).frame(minWidth: 38, alignment: .leading) }
            Text(text).type(.aside).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// 이 단계만 다른 AI 에게.
private struct StageSeat: View {
    let job: Int
    let worker: Worker?
    let plop: Plop
    @State private var seat: Engines.Seat?
    @State private var isChoosing = false

    var body: some View {
        Button { isChoosing.toggle() } label: {
            HStack(spacing: 5) {
                if let worker { EngineDot(worker.ai.dot, side: 6).accessibilityHidden(true) }
                Text(worker?.whole ?? say("바꾸기")).type(.tag, .regular).foregroundStyle(Tone.faint).lineLimit(1)
                Glyph(.next, 9.5, .semibold).foregroundStyle(Tone.trace)
            }
            .padding(.horizontal, 8)
            .frame(minHeight: 24)
            .glass(Capsule(), interactive: true)
            .fixedSize()
            .padding(.vertical, 10)
            .contentShape(Rectangle())
            .padding(.vertical, -10)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("AI 바꾸기"))
        .popup($isChoosing) { SeatMenu(seat: $seat, level: .constant(nil), open: $isChoosing) }
        .onChange(of: seat) { if let seat { plop.assign(job: job, to: seat) } }
    }
}
