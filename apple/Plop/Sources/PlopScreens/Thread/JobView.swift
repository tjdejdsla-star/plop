import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 일 하나를 펼친 것: 어디까지 왔나, 누가 왜, 단계마다 한 것, 쓴 양, 기록.
public struct JobView: View {
    private let id: Int
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init(_ id: Int) { self.id = id }

    public var body: some View {
        let shelf = plop.work.page(job: id)
        Leaf(shelf.value?.job.title ?? say("작업 과정"), kicker: shelf.value?.job.project) {
            Loaded(shelf) { page in JobPaper(page: page, plop: plop).bottomBar { JobActs(job: page.job, thread: page.thread, plop: plop) } }
        } tail: {
            if let thread = shelf.value?.thread { BarButton(.talk, say("대화 보기")) { go(.thread(thread)) } }
        }
        .id(id)
    }
}

private struct JobPaper: View {
    let page: JobPage
    let plop: Plop

    var body: some View {
        Column(gap: Space.large) {
            JobHead(job: page.job)
            if let need = page.need { TurnCard(Turn(need, in: page.thread, title: page.job.title), .head) }
            if let asked = page.asked { Asked(words: asked) }
            if let finish = page.finish { ResultCard(finish, in: page.thread) }
            JobSteps(page: page)
            if let process = page.process { JobUsed(process: process, used: page.job.used) }
            JobTrail(job: page.job.id, plop: plop, log: page.process?.log)
        }
    }
}

/// 지금 어디쯤인지와 맡은 AI.
private struct JobHead: View {
    let job: Job

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            HStack(spacing: 6) {
                sign.padding(.leading, -5)
                Text(words).type(.head).foregroundStyle(Tone.strong)
            }
            if let line { Text(line).type(.row).foregroundStyle(Tone.muted).fixedSize(horizontal: false, vertical: true) }
            if let worker = job.worker ?? job.pick?.worker {
                HStack(spacing: 7) {
                    EngineDot(worker.ai.dot)
                    Text(worker.line).type(.sub, .medium).foregroundStyle(Tone.text)
                    if let used = job.used { Text(used).type(.sub).foregroundStyle(Tone.faint) }
                }
                .padding(.top, 2)
            }
            if let why = job.pick?.why { Text(why).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true) }
            if let handoff = job.handoff { Hint(handoff.line, .move) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private var sign: PlopDesign.Mark {
        switch job.phase {
        case .sorting, .working: .running
        case .asking, .failed: .turn
        case .waiting, .canceled, .done: .waiting
        }
    }

    private var words: String {
        switch job.phase {
        case .sorting: say("누가 할지 정하고 있어요")
        case .waiting: say("차례를 기다려요")
        case .working: say("하고 있어요")
        case .asking: say("답을 기다려요")
        case .failed: say("다 하지 못했어요")
        case .done: say("다 했어요")
        case .canceled: say("멈췄어요")
        }
    }

    private var line: String? {
        switch job.phase {
        case .waiting(let why), .failed(let why): why
        case .working(let now): now
        case .canceled: say("지금까지 한 것은 그대로 있어요")
        case .sorting, .asking, .done: nil
        }
    }
}

/// 맡긴 말 그대로.
private struct Asked: View {
    let words: String
    @State private var isWhole = false

    var body: some View {
        if isLong { Button { isWhole.toggle() } label: { bubble }.buttonStyle(.plain) } else { bubble }
    }

    /// 네 줄에 다 들어가는 말은 누를 것이 없다.
    private var isLong: Bool { words.count > 90 || words.count { $0 == "\n" } > 3 }

    private var bubble: some View {
        Text(words)
            .type(.row)
            .foregroundStyle(Tone.text)
            .lineLimit(isWhole || !isLong ? nil : 4)
            .multilineTextAlignment(.leading)
            .padding(.horizontal, TalkSize.side)
            .padding(.vertical, TalkSize.words)
            .background(Tone.fill, in: .bubble)
            .contentShape(.bubble)
            .accessibilityLabel(say("맡긴 말"))
            .accessibilityValue(words)
    }
}

/// 아래의 단추: 멈추기, 다시 하기, 다른 AI 에게.
private struct JobActs: View {
    let job: Job
    let thread: Int?
    let plop: Plop
    @State private var seat: Engines.Seat?
    @State private var isChoosing = false
    @State private var isStopping = false

    var body: some View {
        HStack(spacing: Space.small) {
            Spacer(minLength: 0)
            GlassButton(seatName ?? (job.phase.isOver ? say("다른 AI 고르기") : say("AI 바꾸기")), .spark) { isChoosing.toggle() }
                .popup($isChoosing) { SeatMenu(seat: $seat, level: .constant(nil), thread: thread, open: $isChoosing) }
            if job.phase.isOver {
                GlassButton(say("다시 하기"), .retry, .main) { again() }
            } else if let seat {
                GlassButton(say("바꿔서 이어 하기"), .check, .main) {
                    plop.assign(job: job.id, to: seat)
                    self.seat = nil
                }
            } else {
                GlassButton(say("멈추기"), .stop, .main) { isStopping = true }
                    .confirm($isStopping, say("멈출까요? 지금까지 한 것은 그대로 둬요"), yes: say("멈추기")) { plop.cancel(job: job.id) }
            }
        }
        .frame(maxWidth: Extent.home)
        .padding(.horizontal, Space.side)
        .padding(.vertical, Space.small)
    }

    private var seatName: String? {
        guard let seat, let ai = AI(engine: seat.engine, model: seat.model) else { return nil }
        return Worker(ai: ai, model: seat.model, effort: seat.effort).line
    }

    private func again() {
        if let seat { plop.assign(job: job.id, to: seat, again: true) } else { plop.retry(job: job.id) }
        seat = nil
    }
}
