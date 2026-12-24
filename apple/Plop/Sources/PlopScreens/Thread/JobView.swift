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
    /// 바꾸려고 고른 AI. 아래 단추를 눌러야 바뀐다.
    @State private var seat: Engines.Seat?

    var body: some View {
        Column(width: Extent.reading) {
            VStack(alignment: .leading, spacing: 0) {
                JobTop(page: page, seat: $seat)
                if let need = page.need { TurnCard(Turn(need, in: page.thread, title: page.job.title), .head).padding(.top, 18) }
                if let handoff = page.job.handoff { Hint(handoff.line, .move).padding(.top, 12) }
                if case .failed(let why) = page.job.phase { JobFailed(why: why).padding(.top, 18) }
                if let finish = page.finish { ResultCard(finish, in: page.thread).padding(.top, 18) }
                JobSteps(page: page, plop: plop)
                if Novel.job.isIn { JobTrail(page: page, plop: plop).padding(.top, 10) }
            }
            .padding(.horizontal, pick(0, 2))
        }
        .bottomBar(on: pick(nil, Tone.card)) { JobDock(page: page, plop: plop, seat: $seat) }
    }
}

// MARK: 머리

/// 지금 어디쯤인지, 이름, 맡은 AI, 프로젝트, 지금까지 쓴 것.
private struct JobTop: View {
    let page: JobPage
    @Binding var seat: Engines.Seat?
    @State private var isChoosing = false

    private var job: Job { page.job }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                state
                Spacer(minLength: Space.small)
                change
            }
            Text(job.title).type(.big).foregroundStyle(Tone.strong).textSelection(.enabled).accessibilityAddTraits(.isHeader).padding(.top, 14)
            if let worker = job.worker ?? job.pick?.worker {
                Text([worker.ai.name, worker.label ?? worker.model, worker.effort?.name].compactMap(\.self).joined(separator: " · "))
                    .type(.sub).foregroundStyle(Tone.faint).padding(.top, 6)
            }
            if let project = job.project { Text(project).type(.sub).foregroundStyle(Tone.faint).lineLimit(1).padding(.top, 5) }
            if let used = job.used ?? job.estimate {
                Text(used).type(.sub).monospacedDigit().foregroundStyle(Tone.trace).contentTransition(.numericText()).padding(.top, 3)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.top, pick(0, -4))
    }

    private var state: some View {
        HStack(spacing: 6) {
            sign.frame(width: 10)
            Text(words).type(.sub, .semibold).foregroundStyle(Tone.muted).lineLimit(1)
        }
        .padding(.horizontal, 11)
        .frame(minHeight: 28)
        .background(Tone.fill, in: Capsule())
        .accessibilityElement(children: .combine)
    }

    private var change: some View {
        Button { isChoosing.toggle() } label: {
            HStack(spacing: 6) {
                if let ai = seat.flatMap({ AI(engine: $0.engine, model: $0.model) }) ?? job.worker?.ai ?? job.pick?.worker?.ai { EngineDot(ai.dot, side: 7).accessibilityHidden(true) }
                Text(seatName ?? say("AI 바꾸기")).type(.tag, .medium).foregroundStyle(Tone.muted).lineLimit(1)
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
        .popup($isChoosing) { SeatMenu(seat: $seat, level: .constant(nil), thread: page.thread, open: $isChoosing) }
    }

    private var seatName: String? {
        guard let seat, let ai = AI(engine: seat.engine, model: seat.model) else { return nil }
        return Worker(ai: ai, model: seat.model, effort: seat.effort).line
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
        switch job.phase {
        case _ where page.need != nil: say("내 차례")
        case .sorting: say("계획을 세우는 중")
        case .waiting: say("시작 대기")
        case .working: say("하는 중")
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
            Text(verbatim: "!").font(.system(size: 12, weight: .black)).foregroundStyle(Tone.page).frame(width: 20, height: 20).background(Tone.strong, in: Circle())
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
    @Binding var seat: Engines.Seat?
    @State private var isStopping = false
    @Environment(\.go) private var go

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
            }
        } else {
            if !job.phase.isOver {
                GlassButton(say("그만두기"), .quit, size: .big, wide: true) { isStopping = true }
            } else if page.thread != nil {
                talk(.plain)
            }
            if let seat {
                GlassButton(job.phase.isOver ? say("바꿔서 다시") : say("바꿔서 이어 하기"), .check, .main, size: .big, wide: true) {
                    plop.assign(job: job.id, to: seat, again: job.phase.isOver)
                    self.seat = nil
                }
            } else if job.phase.isOver {
                GlassButton(say("다시 시도"), .retry, .main, size: .big, wide: true) { plop.retry(job: job.id) }
            } else {
                // 내게 묻는 카드가 떠 있으면 그 카드의 단추가 먼저다
                talk(page.need == nil ? .main : .plain)
            }
        }
    }

    @ViewBuilder private func talk(_ look: GlassButton.Look) -> some View {
        if let thread = page.thread { GlassButton(say("대화 보기"), .talk, look, size: .big, wide: true) { go(.thread(thread)) } }
    }
}
