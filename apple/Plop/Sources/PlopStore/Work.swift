import Foundation
import Observation
import PlopData

/// 일과 결과, 그리고 내 차례.
@Observable public final class Work {
    public private(set) var jobs: [Job] = []
    /// 지금 도는 것과 차례를 기다리는 것.
    public private(set) var going: [Job] = []
    /// 요즘 결과 서른 개. 새것부터다.
    public private(set) var outcomes: [Outcome] = []
    /// `outcomes` 보다 앞의 것. "만든 것"을 끝까지 넘겨 볼 때만 채운다.
    public private(set) var older: [Outcome] = []
    /// 앞에 더 있다. 아직 물어보지 않았으면 서른 개가 찼을 때 있는 것으로 친다.
    public var hasOlder: Bool { isOlderLeft ?? (outcomes.count >= 30) }
    private var isOlderLeft: Bool?
    /// 내가 답할 것들.
    public private(set) var turns: [Turn] = []
    /// 하던 일이 멈춰 서서 묻는 것. 일의 번호로 찾는다.
    public private(set) var held: [Int: Need] = [:]
    /// 내 차례의 수. 배지, 메뉴, 위젯이 모두 이 수를 쓴다.
    public private(set) var count = 0
    /// 안 본 결과의 수.
    public private(set) var fresh = 0
    public private(set) var todos: [Todo] = []
    public private(set) var news: [News] = []
    public private(set) var limit: Limit?
    /// 새 일을 시작하지 않게 멈춰 두었다.
    public private(set) var isPaused = false
    /// 지금 이 Mac 의 화면을 보고 있는 폰.
    public private(set) var watching: [ScreenState.Watcher] = []
    /// 그 Mac 에 떠 있는 시스템의 허용 창. 앞에 있는 것부터.
    public private(set) var macAsks: [MacAsk] = []
    /// 일을 나눠 맡을 수 있는 다른 컴퓨터들. 붙여 둔 것이 없으면 비어 있다.
    public private(set) var peers: [Peer] = []
    /// 그 컴퓨터들에서 하는 중이거나 나를 기다리는 것.
    public let afar: Shelf<[Peer.Row]>

    /// 내 차례 화면에서 `turns` 아래에 놓이는 것: 안 본 결과, 나중에 볼 것, 소식.
    public let inbox: Shelf<Inbox>

    @ObservationIgnored let wire: Wire
    @ObservationIgnored let nudges: Nudges
    @ObservationIgnored private var desks: [Int: Drafting] = [:]

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        inbox = nudges.shelf(wire, API.inbox, on: ["inbox", "msgs", "done"])
        afar = nudges.shelf(wire, API.peerRows, on: ["macs"])
    }

    /// 이 일의 시안을 고르는 자리.
    public func drafting(_ job: Int) -> Drafting {
        if let desk = desks[job] { return desk }
        let desk = Drafting()
        desks[job] = desk
        return desk
    }

    func take(_ world: World) {
        if jobs != world.jobs {
            jobs = world.jobs
            let new = jobs.filter { !$0.phase.isOver }
            if going != new { going = new }
        }
        if outcomes != world.outcomes {
            // 새 결과가 와서 서른 개 밖으로 밀려난 것은 넘겨 둔 것의 앞에 잇는다
            if !older.isEmpty, let edge = world.outcomes.last?.id { older = outcomes.filter { $0.id < edge } + older }
            outcomes = world.outcomes
        }
        let mine = world.turns
        if turns != mine { turns = mine }
        let asked = Dictionary(world.asks.compactMap { ask in ask.job.map { ($0, ask.need) } }) { first, _ in first }
        if held != asked { held = asked }
        if count != mine.count { count = mine.count }
        if fresh != world.fresh { fresh = world.fresh }
        if todos != world.todos { todos = world.todos }
        if news != world.news { news = world.news }
        if limit != world.limit { limit = world.limit }
        if isPaused != world.isPaused { isPaused = world.isPaused }
        if watching != world.watching { watching = world.watching }
        if macAsks != world.macAsks { macAsks = world.macAsks }
        if peers != world.peers { peers = world.peers }
    }

    /// 그 일의 마지막 결과. 시안, 바뀐 파일 수, 견줘 본 말이 여기에 있다.
    public func outcome(of job: Int) -> Outcome? { outcomes.first { $0.job == job } ?? older.first { $0.job == job } }

    func add(older page: OlderOutcomes) {
        let known = Set((outcomes + older).map(\.id))
        older += page.list.filter { !known.contains($0.id) }
        isOlderLeft = page.hasMore && !page.list.isEmpty
    }
    /// 일 하나를 펼친 것.
    public func page(job: Int) -> Shelf<JobPage> { nudges.shared(wire, API.job(job), on: ["jobs", "done"]) }
    /// 그 일이 바꾼 것.
    public func changes(job: Int) -> Shelf<Changes> { nudges.shared(wire, API.changes(job: job), on: ["done"]) }
    public func branches(job: Int) -> Shelf<[Branch]> { nudges.shared(wire, API.branches(job: job), on: ["done"]) }
    /// 그 일의 화면이 열려 있으면 다시 가져온다.
    func refresh(job: Int) {
        nudges.known(API.job(job).call).map { (shelf: Shelf<JobPage>) in shelf.touch() }
        nudges.known(API.branches(job: job).call).map { (shelf: Shelf<[Branch]>) in shelf.touch() }
        nudges.known(API.pulls(job: job).call).map { (shelf: Shelf<[Pull]>) in shelf.touch() }
        nudges.known(API.changes(job: job).call).map { (shelf: Shelf<Changes>) in shelf.touch() }
        nudges.known(API.overlap(job: job).call).map { (shelf: Shelf<Overlap>) in shelf.touch() }
        nudges.known(API.commits(job: job).call).map { (shelf: Shelf<[Commits]>) in shelf.touch() }
    }
}

extension Plop {
    // MARK: 확인할 것과 소식

    public func check(_ todo: Todo, done: Bool = true) {
        act(
            API.check(todo: todo.id, done: done),
            guess { world in
                if let i = world.todos.firstIndex(where: { $0.id == todo.id }) { world.todos[i].isDone = done }
            },
            { [weak self] isDone in if isDone, done { self?.cheers += 1 } })
    }

    public func rename(_ todo: Todo, _ title: String) {
        act(
            API.rename(todo: todo.id, title),
            guess { world in
                if let i = world.todos.firstIndex(where: { $0.id == todo.id }) { world.todos[i].title = title }
            })
    }

    public func drop(_ todo: Todo) { act(API.drop(todo: todo.id), guess { world in world.todos.removeAll { $0.id == todo.id } }) }

    public func reply(to news: News, option: Int) { act(API.reply(message: news.id, option: option), guess { $0.answered(news.id) }) }
    public func reply(to news: News, _ text: String) { act(API.reply(message: news.id, text), guess { $0.answered(news.id) }) }

    public func read(_ news: News) {
        guard news.isUnread else { return }
        act(
            API.read(message: news.id),
            guess { world in
                if let i = world.news.firstIndex(where: { $0.id == news.id }) { world.news[i].isUnread = false }
            },
            work.inbox.cover { inbox in
                if let i = inbox.news.firstIndex(where: { $0.id == news.id }) { inbox.news[i].isUnread = false }
            })
    }

    public func readAllNews() {
        act(
            API.readAllMessages, guess { world in for i in world.news.indices { world.news[i].isUnread = false } },
            work.inbox.cover { inbox in for i in inbox.news.indices { inbox.news[i].isUnread = false } })
    }

    // MARK: 일

    /// 멈춘 일을 다시 한다. 본체의 retry 는 멈춘 일에만 되므로, 끝난 일이면 처음부터 다시 맡긴다.
    public func retry(job: Int) {
        let phase = work.jobs.first { $0.id == job }?.phase ?? work.page(job: job).value?.job.phase
        if phase == .done || phase == nil && work.outcome(of: job) != nil { return afresh(job: job) }
        let guess = guess { $0.set(job, .waiting(why: nil)) { $0.isOver } }
        act(API.retry(job: job), saying: say("다시 차례에 넣었어요")) { guess($0 != nil) }
    }
    /// 처음부터 다시 맡긴다. 누가 할지는 본체가 다시 고른다: 한도에 닿은 AI 는 빠진다.
    public func afresh(job: Int) {
        let guess = guess { $0.set(job, .waiting(why: nil)) { $0.isOver } }
        act(API.assign(job: job, engine: "", model: nil, effort: nil, again: true), saying: say("처음부터 다시 해요")) { guess($0 != nil) }
    }
    /// 멈춘 일은 대화에서 빠진다. 잘못 눌렀으면 알림에서 바로 이어 하게 한다.
    public func cancel(job: Int) {
        // 앞의 결과가 있는 이어 하기면 본체가 그 결과로 되돌려 놓는다. 다시 할 일이 없어 되돌리기도 두지 않는다
        let was = work.jobs.first { $0.id == job }
        let guess = guess { $0.set(job, .canceled) { !$0.isOver } }
        if let was, was.summary != nil, !was.phase.isOver {
            act(API.cancel(job: job), saying: say("멈췄어요. 앞의 결과로 돌아왔어요")) { guess($0 != nil) }
            return
        }
        act(API.cancel(job: job), saying: say("그만뒀어요"), undo: API.retry(job: job)) { guess($0 != nil) }
    }
    /// 견주는 일을 모두 멈춘다.
    public func cancel(race jobs: [Int]) {
        for job in jobs {
            let guess = guess { $0.set(job, .canceled) { !$0.isOver } }
            act(API.cancel(job: job), saying: job == jobs.last ? say("견주기를 멈췄어요") : nil) { guess($0 != nil) }
        }
    }
    public func pause(job: Int) { act(API.pause(job: job)) }
    public func resume(job: Int) { act(API.resume(job: job)) }

    /// 이 일의 결과 카드를 먼저 바꿔 보인다.
    private func result(of job: Int, _ edit: @escaping (inout Outcome) -> Void) -> Cover {
        guess { world in
            for i in world.outcomes.indices where world.outcomes[i].job == job { edit(&world.outcomes[i]) }
        }
    }

    public func rate(job: Int, _ rate: Int) { act(API.rate(job: job, rate), result(of: job) { $0.rate = rate }) }
    public func seen(job: Int) {
        act(API.seen(job: job), result(of: job) { $0.isFresh = false }, work.inbox.cover { $0.results.removeAll { $0.job == job } })
    }

    /// 누가 할지 바꾼다. nil 이면 본체가 다시 고르고, `again` 이면 처음부터 다시 한다. 본체가 받지 않았으면 그 까닭을 돌려준다.
    public func configure(job: Int, to seat: Engines.Seat?, again: Bool = false) async -> String? {
        let isWorking = if case .working = work.jobs.first(where: { $0.id == job })?.phase { true } else { false }
        let call = API.assign(job: job, engine: seat?.engine ?? "", model: seat?.model, effort: seat?.effort, again: again)
        do throws(Fault) { _ = try await wire.tell(call) } catch { return error.line }
        work.refresh(job: job)
        tell(again ? say("바꾼 설정으로 다시 시작해요") : isWorking ? say("바꾼 설정으로 이어서 해요") : say("AI 설정을 바꿨어요"))
        return nil
    }

    public func hold(_ on: Bool) { act(API.hold(on), guess { $0.isPaused = on }) }

    /// 하던 일과 기다리던 일을 모두 그만둔다. 멈춘 일은 스레드에서 다시 시작할 수 있다.
    /// isSure 는 가운데 물음 창에서 이미 답한 것. 바로 멈춘다.
    public func stopAll(isSure: Bool = false) {
        let count = work.going.count
        guard count > 0 else { return remark(say("멈출 일이 없어요")) }
        guard !isSure else {
            let cover = guess { $0.isPaused = true }
            act(API.stopAll, saying: say("모든 일을 멈췄어요"), isSeen: true) { cover($0 != nil) }
            return
        }
        later(say("일 \(count)개를 모두 멈춰요"), API.stopAll, guess { $0.isPaused = true })
    }
    public func order(jobs: [Int]) { act(API.order(jobs: jobs)) }

    /// 결과 카드의 단추. 화면이 해야 할 일(열기, 쓰는 칸)은 돌려준다.
    @discardableResult
    public func press(_ next: Next, job: Int, thread: Int?) -> Next.Act? {
        switch next.act {
        case .again: retry(job: job)
        case .afresh: afresh(job: job)
        case .cancel: cancel(job: job)
        case .follow(let text): send(Line(text, thread: thread, job: job))
        case .call(let call): act(call, saying: say("\(next.label) · 알렸어요")) { _ in }
        case .reply(let message, let option): act(API.reply(message: message, option: option), guess { $0.answered(message) })
        case .check, .open, .web, .share, .write, .other: return next.act
        }
        return nil
    }

    /// 그 일의 가지를 보고 있는 화면은 본체가 받은 뒤에 다시 묻는다.
    private func branch(_ job: Int, _ call: Call) {
        act(call, refresh: { [weak self] in self?.work.refresh(job: job) }) { [weak self] in if $0 != nil { self?.work.refresh(job: job) } }
    }

    public func merge(job: Int) { branch(job, API.merge(job: job)) }
    public func drop(job: Int, deletesBranch: Bool = false) { branch(job, API.drop(job: job, deletesBranch: deletesBranch)) }
    public func undoMerge(job: Int) { branch(job, API.undoMerge(job: job)) }
}

/// 답한 뒤 본체가 할 일을 화면에서 먼저 해 두는 것. 본체의 소식이 먼저 와 있으면 아무것도 바꾸지 않는다.
nonisolated extension World {
    mutating func close(ask: Int) {
        let job = asks.first { $0.id == ask }?.job
        asks.removeAll { $0.id == ask }
        pending.removeAll { $0.need?.ask == ask }
        if let job, !asks.contains(where: { $0.job == job }) { set(job, .working(now: nil)) { $0 == .asking } }
    }

    mutating func finish(todo: Int) {
        if let i = todos.firstIndex(where: { $0.id == todo }) { todos[i].isDone = true }
    }

    mutating func answered(_ message: Int) {
        guard let i = news.firstIndex(where: { $0.id == message }) else { return }
        news[i].isWaiting = false
        news[i].isUnread = false
    }

    mutating func set(_ job: Int, _ phase: Job.Phase, if fits: (Job.Phase) -> Bool) {
        if let i = jobs.firstIndex(where: { $0.id == job }), fits(jobs[i].phase) { jobs[i].phase = phase }
    }
}
