import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 하는 중인 일 하나. 돌고 있거나 단계가 있으면 카드로, 차례를 기다리거나 멈췄으면 한 줄로. 누르면 과정을 펼친 화면으로.
struct GoingCard: View {
    private let job: Int
    private let title: String
    private let steps: [Step]
    private let now: String?
    private let worker: Worker?
    private let state: State
    /// 끝난 걸음에 걸린 초.
    private let took: Int?
    /// 도는 중에 묻는 것이 아니라 아직 돌지 않는 걸음이다. 표시는 빈 고리로 둔다.
    private let isStill: Bool
    /// plop 의 답 바로 뒤에 이어진 걸음. 꺾인 선으로 시작한다.
    private let isBent: Bool
    /// 아래의 내 차례가 다시 하기를 이미 내놓았다.
    private let isAnswered: Bool
    private let plop: Plop
    @Environment(\.go) private var go
    @Environment(\.thud) private var thud

    private enum State { case going, queued, mine, failed, rest, done }

    /// need 는 이 일이 지금 내게 묻는 것. 걸음이 아직 돈다고 적혀 있어도 묻는 동안에는 서 있는 것이다.
    /// 시작하기 전에 묻는 걸음은 그대로 기다림이다. 물음은 바로 아래 내 차례 카드가 말한다.
    init(_ run: Item.Run, need: Need?, isBent: Bool = false, plop: Plop) {
        job = run.job
        title = run.title
        steps = run.steps
        now = run.now ?? run.sum
        worker = run.worker
        took = run.took
        isStill = run.state != .now
        self.isBent = isBent
        state =
            if run.hasFailed || run.state == .failed { .failed }
            else if run.isWaiting || run.state == .mine || (need != nil && run.state == .now) { .mine }
            else if run.state == .done { .done }
            else { run.isQueued ? .queued : .going }
        isAnswered = need?.acts.isEmpty == false
        self.plop = plop
    }

    init(_ work: Item.Work, plop: Plop) {
        job = work.job
        title = work.title
        steps = work.steps
        now = work.now
        worker = work.worker
        took = nil
        isStill = false
        isBent = false
        state =
            switch work.phase {
            case .working: work.isQueued ? .queued : .going
            case .mine: .mine
            case .fresh, .rest: .rest
            }
        isAnswered = false
        self.plop = plop
    }

    #if os(macOS)
    /// Mac 에서는 카드가 아니라 한 줄이다: 표시, 지금 하는 것, 몇 번째 걸음.
    var body: some View {
        HStack(spacing: 10) {
            Button { go(.job(job)) } label: {
                HStack(spacing: 10) {
                    sign
                    Text(line ?? title).type(15, .medium).foregroundStyle(Tone.strong).multilineTextAlignment(.leading)
                    if steps.count > 1 { Text("\(min(done + 1, steps.count))/\(steps.count)").type(13).monospacedDigit().foregroundStyle(Tone.muted) }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            if state == .failed, !isAnswered { GlassButton(say("다시 하기"), .retry, size: .small) { plop.retry(job: job) } }
        }
        .help(title)
        .contextMenu { MenuLines(groups) }
        .accessibilityHint(say("과정을 펼쳐 봐요"))
    }

    @ViewBuilder private var sign: some View {
        switch state {
        case .going: PlopDesign.Mark.running
        case .mine: PlopDesign.Mark.turn
        case .failed: Glyph(.info, 13, .medium).foregroundStyle(Tone.strong).frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
        case .done: Glyph(.check, 12, .semibold).foregroundStyle(Tone.trace).frame(width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot)
        case .queued, .rest: PlopDesign.Mark.waiting
        }
    }
    #else
    var body: some View {
        HStack(alignment: .top, spacing: Space.small) {
            Button { go(.job(job)) } label: { if isCard { card } else { slim } }
                .buttonStyle(DimStyle())
                .heldMenu { groups }
                .accessibilityHint(say("과정을 펼쳐 봐요"))
            if state == .failed, !isAnswered {
                Button { thud(); plop.retry(job: job) } label: {
                    Text(say("다시 하기")).type(.sub, .semibold).foregroundStyle(Tone.strong).padding(.vertical, 13).contentShape(Rectangle()).padding(.vertical, -13)
                }
                .buttonStyle(DimStyle())
            }
        }
    }
    #endif

    private var isCard: Bool { state == .going || (state != .failed && state != .done && !steps.isEmpty) }

    // MARK: 카드

    private var card: some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 8) {
                if isBent { Glyph(.move, 10.5, .medium).foregroundStyle(Tone.trace).frame(width: 12) }
                dot(7)
                Text(title).type(.value, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                Spacer(minLength: 6)
                Text(steps.isEmpty ? word : "\(min(done + 1, steps.count)) / \(steps.count)").type(.tag, .semibold).monospacedDigit().foregroundStyle(Tone.muted).lineLimit(1)
                Glyph(.next, 10.5, .semibold).foregroundStyle(Tone.trace)
            }
            if let worker { WorkerLine(worker, isStrong: true) }
            if !steps.isEmpty {
                Steps(done: done, of: steps.count, now: !steps.contains { $0.state == .now } ? .none : state == .going ? .moving : .still, height: 3.5)
                VStack(alignment: .leading, spacing: 6) { ForEach(steps) { row($0) } }.padding(.top, 1)
            } else if let line {
                Text(line).type(.sub).foregroundStyle(Tone.faint).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
            }
            guessed
        }
        .contentTransition(.opacity)
        .animation(Move.small, value: line)
        .padding(.horizontal, pick(16, 22))
        .padding(.vertical, 14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Tone.card, in: .bubble)
        .overlay { Bubble().strokeBorder(Tone.line, lineWidth: 1) }
        .contentShape(.bubble)
        .padding(.horizontal, -TalkSize.out)
        .padding(.vertical, 3)
    }

    private func row(_ step: Step) -> some View {
        let isNow = step.id == current?.id
        return HStack(alignment: .firstTextBaseline, spacing: 8) {
            Group {
                if step.state == .done { Glyph(.check, 9.5, .semibold).foregroundStyle(Tone.trace) } else if isNow { dot(5.5) } else { ring(6) }
            }
            .frame(width: 12)
            VStack(alignment: .leading, spacing: 2) {
                Text(step.title).type(.sub, isNow ? .semibold : .regular)
                    .foregroundStyle(isNow ? Tone.strong : step.state == .done ? Tone.faint : Tone.trace)
                if isNow, let line, line != step.title { Text(line).lineSpacing(0).type(.tag, .regular).foregroundStyle(Tone.faint).lineLimit(2) }
            }
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: 한 줄

    private var slim: some View {
        HStack(alignment: .top, spacing: 8) {
            if isBent { Glyph(.move, 10.5, .medium).foregroundStyle(Tone.trace).frame(width: 12, height: 18) }
            Group {
                switch state {
                case .going, .mine: dot(6)
                case .done: Glyph(.check, 10, .semibold).foregroundStyle(Tone.trace)
                case .failed: Glyph(.alert, 10, .bold).foregroundStyle(Tone.text)
                case .queued, .rest: ring(7)
                }
            }
            .frame(width: 12, height: 18)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).type(.sub).foregroundStyle(state == .going ? Tone.muted : Tone.faint).lineLimit(1)
                if let worker { WorkerLine(worker) }
                if let line { Text(line).type(.sub).foregroundStyle(Tone.trace).lineLimit(state == .failed ? 4 : 2).multilineTextAlignment(.leading) }
                guessed
            }
            Spacer(minLength: 8)
            if state != .failed { Text(word).type(.tag, .regular).monospacedDigit().foregroundStyle(Tone.trace).lineLimit(1).frame(minHeight: 18) }
        }
        .frame(minHeight: 26)
        .contentShape(Rectangle())
    }

    /// 아직 기다리는 걸음에는 얼마나 걸리고 한도를 얼마나 쓸지 한 줄.
    @ViewBuilder private var guessed: some View {
        if state == .queued, let words = plop.work.jobs.first(where: { $0.id == job })?.estimate {
            Text(words).type(.tag, .regular).monospacedDigit().foregroundStyle(Tone.trace).lineLimit(1)
        }
    }

    // MARK: 표시와 글

    /// 도는 중이면 맡은 AI 의 색, 내 답을 기다리면 노란 점.
    @ViewBuilder private func dot(_ side: CGFloat) -> some View {
        switch state {
        case .going: if let worker { EngineDot(worker.ai.dot, side: side) } else { Circle().fill(Tone.strong).overlay { Sheen() }.frame(width: side, height: side) }
        case .mine: if isStill { ring(side) } else { Circle().fill(Tone.turn).frame(width: side, height: side).accessibilityLabel(say("내 차례")) }
        case .queued, .failed, .rest, .done: ring(side)
        }
    }

    private func ring(_ side: CGFloat) -> some View { Circle().strokeBorder(Tone.trace, lineWidth: 1.2).frame(width: side, height: side) }

    private var word: String {
        switch state {
        case .going: say("지금")
        case .mine: say("내 차례")
        case .failed: ""
        case .done: took.map { $0 >= 60 ? say("\($0 / 60)분") : say("\(max($0, 1))초") } ?? ""
        case .queued, .rest: say("기다림")
        }
    }

    private var done: Int { steps.count { $0.state == .done } }

    /// 하고 있는 단계. 적혀 있지 않으면 아직 안 한 첫 단계.
    private var current: Step? {
        steps.first { [.now, .mine, .failed].contains($0.state) } ?? (state == .going ? steps.first { $0.state == .ahead } : nil)
    }

    /// 지금 하는 것. 없으면 하고 있는 단계의 이름, 그것도 제목과 같으면 적지 않는다.
    private var line: String? {
        if state == .failed, now == nil, let current { return current.error ?? say("‘\(current.title)’에서 멈췄어요") }
        let words = now ?? current?.error ?? (state == .done ? nil : current?.title)
        return words == title ? nil : words
    }

    // MARK: 메뉴

    private var isQueued: Bool {
        plop.work.going.contains { if case .waiting = $0.phase { $0.id == job } else { false } }
    }

    private var groups: [[MenuItem]] {
        var first = [MenuItem(say("과정 보기"), .steps) { go(.job(job)) }]
        switch state {
        case .going, .queued, .mine:
            // 이미 하고 있는 일은 앞으로 당길 것이 없다
            if isQueued { first.append(MenuItem(say("먼저 하기"), .send) { plop.first(job: job) }) }
            first.append(MenuItem(say("멈추기"), .stop) { plop.cancel(job: job) })
        case .failed, .rest, .done: first.append(MenuItem(say("다시 하기"), .retry) { plop.retry(job: job) })
        }
        return [first]
    }
}

/// 맡은 AI: 색 점과 모델, 힘.
struct WorkerLine: View {
    private let worker: Worker
    private let isStrong: Bool

    init(_ worker: Worker, isStrong: Bool = false) {
        self.worker = worker
        self.isStrong = isStrong
    }

    var body: some View {
        HStack(spacing: 5) {
            EngineDot(worker.ai.dot, side: 6).accessibilityHidden(true)
            // 모델을 모르면 점만으로 말한다
            if worker.model != nil || worker.effort != nil {
                Text([worker.label ?? worker.model, worker.effort?.name].compactMap(\.self).joined(separator: " · "))
                    .type(.tag, isStrong ? .medium : .regular)
                    .foregroundStyle(isStrong ? Tone.muted : Tone.faint)
                    .lineLimit(1)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(worker.line)
    }
}
