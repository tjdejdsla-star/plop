import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 하는 중인 일 하나: 무엇을, 누가, 어디까지, 지금 무엇을. 누르면 과정을 펼친 화면으로.
struct GoingCard: View {
    private let job: Int
    private let title: String
    private let steps: [Step]
    private let now: String?
    private let worker: Worker?
    private let state: State
    private let plop: Plop
    @Environment(\.go) private var go

    private enum State { case going, mine, failed, rest }

    /// asks 는 이 일이 지금 내게 묻고 있는지. 걸음이 아직 돈다고 적혀 있어도 묻는 동안에는 서 있는 것이다.
    init(_ run: Item.Run, asks: Bool = false, plop: Plop) {
        job = run.job
        title = run.title
        steps = run.steps
        now = run.now ?? run.sum
        worker = run.worker
        state = run.hasFailed || run.state == .failed ? .failed : asks || run.isWaiting || run.state == .mine ? .mine : run.state == .done ? .rest : .going
        self.plop = plop
    }

    init(_ work: Item.Work, plop: Plop) {
        job = work.job
        title = work.title
        steps = work.steps
        now = work.now
        worker = work.worker
        state =
            switch work.phase {
            case .working: .going
            case .mine: .mine
            case .fresh, .rest: .rest
            }
        self.plop = plop
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { go(.job(job)) } label: { face }.buttonStyle(.plain)
            if state == .failed {
                GlassButton(say("다시 하기"), .retry, size: .small) { plop.retry(job: job) }
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .padding([.horizontal, .bottom], Space.medium)
            }
        }
        .plate()
        .heldMenu { groups }
        .padding(.trailing, TalkSize.card)
        .accessibilityHint(say("과정을 펼쳐 봐요"))
    }

    private var face: some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 6) {
                sign.padding(.leading, -5)
                Text(title).type(.row, .semibold).foregroundStyle(Tone.strong).lineLimit(2).multilineTextAlignment(.leading)
                Spacer(minLength: Space.small)
                if let worker { EngineDot(worker.ai.dot).accessibilityLabel(worker.ai.name) }
            }
            if steps.count > 1 { Steps(done: done, of: steps.count, running: state == .going) }
            if let line {
                Text(line)
                    .type(.sub)
                    .foregroundStyle(Tone.muted)
                    .lineLimit(state == .failed ? 4 : 1)
                    .multilineTextAlignment(.leading)
                    .contentTransition(.opacity)
                    .animation(Move.small, value: line)
            }
        }
        .padding(Space.medium + 2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.bubble)
    }

    @ViewBuilder private var sign: some View {
        switch state {
        case .going: PlopDesign.Mark.running
        case .mine: PlopDesign.Mark.turn
        case .failed: Glyph(.info, 13, .medium).foregroundStyle(Tone.strong).frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
        case .rest: PlopDesign.Mark.waiting
        }
    }

    private var done: Int { steps.count { $0.state == .done } }

    /// 지금 하는 것. 없으면 하고 있는 단계의 이름, 그것도 제목과 같으면 적지 않는다.
    private var line: String? {
        if state == .mine { return say("답을 기다려요") }
        let step = steps.first { $0.state == .now || $0.state == .failed }
        let words = now ?? step?.error ?? step?.title
        return words == title ? nil : words
    }

    private var groups: [[MenuItem]] {
        var first = [MenuItem(say("과정 보기"), .steps) { go(.job(job)) }]
        switch state {
        case .going, .mine:
            first.append(MenuItem(say("먼저 하기"), .send) { plop.first(job: job) })
            first.append(MenuItem(say("멈추기"), .stop) { plop.cancel(job: job) })
        case .failed, .rest: first.append(MenuItem(say("다시 하기"), .retry) { plop.retry(job: job) })
        }
        return [first]
    }
}
