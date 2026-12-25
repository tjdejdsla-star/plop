import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 일 하나를 펼친 것: 어디까지 왔나, 누가, 내게 묻는 것, 단계마다 한 것. 더 자세한 것은 맨 아래에 접어 둔다.
public struct JobView: View {
    private let id: Int
    @Environment(Plop.self) private var plop

    public init(_ id: Int) { self.id = id }

    public var body: some View {
        let shelf = plop.work.page(job: id)
        Leaf(shelf.value?.job.title ?? say("작업 과정"), .own, width: Extent.reading) {
            Loaded(shelf) { page in JobPaper(page: page.holding(plop.work.held[id]), plop: plop) }
        }
        .id(id)
    }
}

private extension JobPage {
    /// 본체의 쪽에는 이 일이 내게 묻는 것이 실리지 않을 때가 있다. 내 차례에 와 있으면 그것을 함께 보인다.
    func holding(_ asked: Need?) -> JobPage {
        guard need == nil, !job.phase.isOver, let asked else { return self }
        var page = self
        (page.need, page.job.phase) = (asked, .asking)
        return page
    }
}

private struct JobPaper: View {
    let page: JobPage
    let plop: Plop

    var body: some View {
        Column(width: Extent.reading) {
            VStack(alignment: .leading, spacing: 0) {
                JobTop(page: page, isPaused: plop.work.isPaused)
                if let need = page.need { TurnCard(Turn(need, in: page.thread, title: page.job.title), .head).padding(.top, 18) }
                if let basis = page.job.basis { BasisLines(basis).padding(.top, 12) }
                if let handoff = page.job.handoff { HandoffLine(handoff: handoff).padding(.top, 12) }
                if case .failed(let why) = page.job.phase { JobFailed(why: why).padding(.top, 18) }
                if let finish = page.finish, page.job.phase.hasResult { ResultCard(finish, in: page.thread).padding(.top, 18) }
                JobSteps(page: page, plop: plop)
                JobTrail(page: page, plop: plop)
            }
            .padding(.horizontal, pick(0, 2))
        }
        .bottomBar(on: pick(nil, Tone.card)) { JobDock(page: page, plop: plop) }
    }
}

extension Job.Phase {
    /// 결과를 보일 때인가. 멈춘 일은 어디까지 하다 왜 멈췄는지를 보인다.
    var hasResult: Bool { if case .failed = self { false } else { isOver } }
}

// MARK: 머리

/// 지금 어디쯤인지, 이름, 맡은 AI, 프로젝트, 지금까지 쓴 것.
private struct JobTop: View {
    let page: JobPage
    let isPaused: Bool
    @Environment(\.go) private var go

    private var job: Job { page.job }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                state
                Spacer(minLength: Space.small)
                // 여러 일로 나눠 하는 큰 일은 단계마다 바꾼다
                if job.isLarge { dot } else { change }
            }
            Text(job.title).type(.big).foregroundStyle(Tone.strong).textSelection(.enabled).accessibilityAddTraits(.isHeader).padding(.top, 14)
            if let worker = job.worker ?? job.pick?.worker {
                Text([worker.ai.name, worker.label ?? worker.model, worker.effort?.name].compactMap(\.self).joined(separator: " · "))
                    .type(.sub).foregroundStyle(Tone.faint).padding(.top, 6)
            }
            if let project = job.project { Text(project).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).padding(.top, 5) }
            if !hasFailed, let used = job.used ?? job.estimate {
                Text(used).type(.sub).monospacedDigit().foregroundStyle(Tone.trace).contentTransition(.numericText()).padding(.top, 3)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.top, pick(0, -4))
    }

    /// 멈춘 일에는 쓴 양을 적지 않는다. 아래의 멈춘 까닭이 먼저다.
    private var hasFailed: Bool { if case .failed = job.phase { true } else { false } }

    private var state: some View {
        HStack(spacing: 6) {
            sign.frame(width: 10)
            Text(words).type(.sub, .semibold).foregroundStyle(Tone.muted).lineLimit(1)
        }
        .padding(.horizontal, 11)
        .frame(minHeight: 28)
        .background(Tone.well, in: Capsule())
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var dot: some View {
        if let ai = job.worker?.ai ?? job.pick?.worker?.ai { EngineDot(ai.dot, side: 7) }
    }

    private var change: some View {
        Button { go(.seat(job.id, again: job.phase.isOver)) } label: {
            HStack(spacing: 6) {
                dot.accessibilityHidden(true)
                Text(say("AI 바꾸기")).type(.tag, .medium).foregroundStyle(Tone.muted).lineLimit(1)
                Glyph(.next, 10, .semibold).foregroundStyle(Tone.trace)
            }
            .padding(.horizontal, 10)
            .frame(minHeight: 28)
            .glass(Capsule(), interactive: true)
            .padding(.vertical, 8)
            .contentShape(Rectangle())
            .padding(.vertical, -8)
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder private var sign: some View {
        switch job.phase {
        case _ where page.need != nil: PlopDesign.Mark.turn
        case .sorting, .working: PlopDesign.Mark.running
        case .asking, .failed: PlopDesign.Mark.turn
        case .waiting, .canceled: PlopDesign.Mark.waiting
        case .done: Glyph(.check, 10, .bold).foregroundStyle(Tone.muted)
        }
    }

    private var words: String {
        let isNext = job.steps.round != nil
        return switch job.phase {
        case _ where page.need != nil: say("내 차례")
        case .sorting: say("계획을 세우는 중")
        case .waiting where isPaused: say("잠깐 쉬는 중")
        case .waiting: isNext ? say("이전 단계 대기") : say("시작 대기")
        case .working: isNext ? say("이어서 하는 중") : say("하는 중")
        case .asking: say("내 차례")
        case .failed: say("중단")
        case .done: say("끝남")
        case .canceled: say("그만둠")
        }
    }
}

/// 왜 멈췄는지.
private struct JobFailed: View {
    let why: String?

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Glyph(.alert, 11, .black).foregroundStyle(Tone.page).frame(width: 20, height: 20).background(Tone.strong, in: Circle())
            Text(why ?? say("작업 중단")).type(.value).foregroundStyle(Tone.strong).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
        }
        .padding(14)
        .accessibilityElement(children: .combine)
    }
}

// MARK: 아래 단추

/// 버금 단추는 왼쪽, 주된 것은 오른쪽. 그만두기는 같은 자리에서 한 번 더 묻는다.
private struct JobDock: View {
    let page: JobPage
    let plop: Plop
    @State private var isStopping = false
    @Environment(\.go) private var go
    @Environment(\.leave) private var leave

    private var job: Job { page.job }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            if isStopping {
                VStack(alignment: .leading, spacing: 4) {
                    Text(say("작업을 중단할까요?")).type(.body, .semibold).foregroundStyle(Tone.strong)
                    Text(say("지금까지의 변경은 유지됩니다.")).type(.sub).foregroundStyle(Tone.faint)
                }
                .padding(.horizontal, 4)
            }
            HStack(spacing: 10) { buttons }
        }
        .padding(.top, 14)
        .padding(.bottom, 8)
        .talkWidth()
        .animation(Move.small, value: isStopping)
    }

    @ViewBuilder private var buttons: some View {
        if isStopping {
            GlassButton(say("아니요"), size: .big, wide: true) { isStopping = false }
            GlassButton(say("그만두기"), nil, .main, size: .big, wide: true) {
                isStopping = false
                plop.cancel(job: job.id)
                leave?()
            }
        } else if case .failed = job.phase {
            GlassButton(say("그만두기"), size: .big, wide: true) { isStopping = true }
            if job.canRetry { again }
        } else if job.phase.isOver {
            talk(.plain)
            again
        } else {
            GlassButton(say("그만두기"), .quit, size: .big, wide: true) { isStopping = true }
            // 내게 묻는 카드가 떠 있으면 그 카드의 단추가 먼저다
            talk(page.need == nil ? .main : .plain)
        }
    }

    /// 다시 차례에 넣으면 볼 것이 없다. 있던 데로 돌아간다.
    private var again: some View {
        GlassButton(say("다시 시도"), .retry, .main, size: .big, wide: true) {
            plop.retry(job: job.id)
            leave?()
        }
    }

    @ViewBuilder private func talk(_ look: GlassButton.Look) -> some View {
        if let thread = page.thread { GlassButton(say("대화 보기"), .talk, look, size: .big, wide: true) { go(.thread(thread)) } }
    }
}
