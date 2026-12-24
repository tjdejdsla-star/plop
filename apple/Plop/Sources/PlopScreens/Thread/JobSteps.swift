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
    /// 끝낸 뒤의 한 줄.
    var about: String?
    /// 이 단계에 맡긴 말.
    var task: String?
    /// 지금 하는 것.
    var now: String?
    var inner: [Step] = []
    var notes: [Note] = []
    /// AI 를 바꿀 수 있는 단계면 그 일의 번호.
    var job: Int?
    var worker: Worker?
    /// 이어서 시킨 차례면 몇 번째인지.
    var round = 0

    struct Note: Identifiable {
        var id: Int
        var at: String?
        /// 남긴 말. 허용한 것이면 비어 있다.
        private var words = ""
        /// 물어보지 않고 허용한 것들을 묶은 줄이면 하나하나 무엇이었는지.
        private(set) var allowed: [String] = []

        var text: String { allowed.isEmpty ? words : say("자동으로 허용한 것 \(allowed.count)개") }

        init(id: Int, at: String?, text: String) { (self.id, self.at, words) = (id, at, text) }

        init(_ note: JobPage.Note) {
            (id, at) = (note.id, note.at.map(Moment.clock))
            if note.isAllowed { allowed = [note.text] } else { words = note.text }
        }

        /// 이어진 허용은 한 줄로 묶는다.
        static func list(_ notes: [Note]) -> [Note] {
            notes.reduce(into: []) { out, note in
                if note.allowed.isEmpty || out.last?.allowed.isEmpty ?? true { out.append(note) } else { out[out.count - 1].allowed += note.allowed }
            }
        }
    }

    static func list(_ page: JobPage) -> [Stage] {
        if page.job.phase.hasResult || page.job.steps.isEmpty, let phases = page.process?.phases, !phases.isEmpty {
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
            let log = page.logs.first { $0.id == index }
            let notes = log.flatMap { $0.notes.isEmpty ? nil : $0.notes } ?? page.notes.filter { ($0.step ?? now) == index }
            return Stage(
                id: index, title: step.title, state: step.state, meta: worker?.whole, error: step.error ?? log?.error, about: log?.summary, task: log?.body,
                now: log?.now, inner: log?.inner ?? step.inner, notes: Note.list(notes.map(Note.init)),
                job: step.canEdit ? step.job : nil, worker: worker, round: step.round)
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
            if isAgain {
                Waits(say("이어서 진행 준비 중")).padding(.top, 24)
            } else if let waiting {
                Text(waiting).type(.value).foregroundStyle(Tone.faint).padding(.top, 24)
            }
        } else {
            // 이어서 시킨 차례를 하는 중이면 어디까지 왔는지는 그 차례만으로 센다
            let round = page.job.steps.round
            if page.finish == nil || !page.job.phase.hasResult { bar(round.map { round in stages.filter { $0.round == round } } ?? stages).padding(.top, 22) }
            VStack(alignment: .leading, spacing: 0) {
                ForEach(stages.indices, id: \.self) { index in
                    let stage = stages[index]
                    if stage.round > 0, index == 0 || stages[index - 1].round != stage.round { RoundLine(round: stage.round, isNow: stage.round == round) }
                    StageRow(stage: stage, now: now).opacity(round.map { stage.round < $0 } ?? false ? 0.58 : 1)
                }
            }
            .padding(.top, 8)
        }
    }

    private var now: String? { if case .working(let now) = page.job.phase { now } else { nil } }

    /// 앞의 결과가 있으면 새로 시작하는 것이 아니라 이어서 하려는 것이다.
    private var isAgain: Bool {
        switch page.job.phase {
        case .sorting: page.result != nil
        case .waiting: page.result != nil
        default: false
        }
    }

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
            Steps(done: done, of: stages.count, now: page.job.phase.hasResult || current?.state != .now ? .none : page.job.phase.isOver ? .still : .moving, height: 4)
            HStack(spacing: Space.small) {
                Text(current?.title ?? (page.job.phase.isOver ? say("완료") : say("마무리 중"))).type(.sub, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                Spacer(minLength: 6)
                Text(verbatim: "\(min(done + 1, stages.count)) / \(stages.count)").type(.aside).monospacedDigit().foregroundStyle(Tone.faint)
            }
            Hairline()
        }
    }
}

extension [Step] {
    /// 이어서 시킨 차례 가운데 아직 끝나지 않은 것. 없으면 nil.
    var round: Int? { filter { $0.round > 0 && $0.state != .done }.map(\.round).max() }
}

/// 이어서 시킨 차례가 시작되는 자리.
private struct RoundLine: View {
    let round: Int
    let isNow: Bool

    var body: some View {
        HStack(spacing: 7) {
            Glyph(.move, 10.5, .semibold)
            Text(round > 1 ? say("이어서 \(round)차") : say("이어서 하는 일")).type(.tag, .semibold)
            Rectangle().fill(CardInk.line).frame(height: 1)
        }
        .foregroundStyle(isNow ? Tone.muted : Tone.faint)
        .padding(.top, 10)
        .padding(.bottom, 4)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// 물어보지 않고 허용한 것들. 누르면 무엇이었는지 하나하나 펼쳐진다.
private struct AllowedRow: View {
    let note: Stage.Note
    @State private var isOpen = false
    @Environment(\.unfold) private var unfold

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button { unfold { isOpen.toggle() } } label: {
                HStack(spacing: 6) {
                    LogRow(at: note.at, text: note.text)
                    Glyph(.down, 9, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .feel(isOpen)
            .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
            if isOpen {
                ForEach(note.allowed.indices, id: \.self) { LogRow(at: note.at == nil ? nil : "", text: note.allowed[$0]) }.transition(.opacity)
            }
        }
    }
}

/// 단계 하나. 누르면 그 안에서 한 것이 펼쳐진다.
private struct StageRow: View {
    let stage: Stage
    let now: String?
    @State private var isOpen = false
    @Environment(\.unfold) private var unfold

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.small) {
                Button { unfold { isOpen.toggle() } } label: { head }
                    .buttonStyle(.plain)
                    .feel(isOpen)
                    .accessibilityElement(children: .combine)
                    .accessibilityValue([word, stage.meta, isOpen ? say("펼침") : say("접힘")].compactMap(\.self).joined(separator: ", "))
                if let seat { StageSeat(job: seat, worker: stage.worker, again: stage.state == .failed) }
            }
            if isOpen { StageInside(stage: stage, now: now).padding(.leading, 28).padding(.bottom, 8).transition(.opacity) }
        }
    }

    private var head: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            StageSign(state: stage.state).frame(width: 16)
            VStack(alignment: .leading, spacing: 3) {
                Text(stage.title).type(.plain, isNow ? .semibold : .regular).foregroundStyle(stage.state == .ahead ? Tone.faint : Tone.strong)
                if isNow, !isOpen, let line = stage.notes.last(where: \.allowed.isEmpty)?.text ?? stage.now ?? now { Text(line).lineSpacing(0).type(.sub).foregroundStyle(Tone.faint).transition(.opacity) }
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
    private var seat: Int? { stage.job }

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

/// 펼친 단계의 속: 막힌 까닭, 한 것, 맡긴 말, 작은 걸음, 그때그때 남긴 말.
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
                if stage.task != nil || !stage.inner.isEmpty || !stage.notes.isEmpty { Hairline() }
            }
            if let task = stage.task { Text(task).type(.sub).foregroundStyle(Tone.faint) }
            ForEach(stage.inner) { step in
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    StageSign(state: step.state, isSmall: true).frame(width: 12)
                    Text(step.title).type(.sub, step.state == .now ? .medium : .regular).foregroundStyle(step.state == .ahead ? Tone.faint : Tone.muted)
                }
            }
            if !stage.inner.isEmpty, !stage.notes.isEmpty { Hairline() }
            ForEach(stage.notes) { LogEntry(note: $0) }
            if stage.notes.isEmpty, stage.state == .now, let now = stage.now ?? now { Text(now).type(.sub).foregroundStyle(Tone.muted) } else if isBare { Text(empty).type(.sub).foregroundStyle(Tone.faint) }
        }
        .textSelection(.enabled)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(Tone.well, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private var isBare: Bool { stage.error == nil && stage.about == nil && stage.task == nil && stage.inner.isEmpty && stage.notes.isEmpty }

    private var empty: String {
        switch stage.state {
        case .ahead: say("이전 단계 대기")
        case .done: say("단계 완료")
        default: say("아직 남은 기록이 없어요")
        }
    }
}

/// 하는 동안 남긴 말을 단계를 가리지 않고 새것부터. 하나뿐이면 단계 아래에 이미 보이므로 모으지 않는다.
struct JobNotes: View {
    private let notes: [Stage.Note]

    var count: Int { notes.count }

    init?(_ page: JobPage) {
        guard page.notes.count > 1 else { return nil }
        notes = Stage.Note.list(page.notes.suffix(12).reversed().map(Stage.Note.init))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) { ForEach(notes) { LogEntry(note: $0) } }.textSelection(.enabled)
    }
}

/// 남긴 말 하나. 허용한 것들을 묶은 줄은 펼쳐진다.
private struct LogEntry: View {
    let note: Stage.Note

    var body: some View {
        if note.allowed.isEmpty { LogRow(at: note.at, text: note.text) } else { AllowedRow(note: note) }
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
    let again: Bool
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.seat(job, again: again)) } label: {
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
    }
}
