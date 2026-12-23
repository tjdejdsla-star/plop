import Foundation
import Observation
import PlopData

/// 일과 결과, 그리고 내 차례.
@Observable public final class Work {
    public private(set) var jobs: [Job] = []
    /// 지금 도는 것과 차례를 기다리는 것.
    public private(set) var going: [Job] = []
    public private(set) var outcomes: [Outcome] = []
    /// 내가 답할 것들.
    public private(set) var turns: [Turn] = []
    /// 내 차례의 수. 배지, 메뉴, 위젯이 모두 이 수를 쓴다.
    public private(set) var count = 0
    /// 안 본 결과의 수.
    public private(set) var fresh = 0
    public private(set) var todos: [Todo] = []
    public private(set) var news: [News] = []
    public private(set) var limit: Limit?
    /// 새 일을 시작하지 않게 멈춰 두었다.
    public private(set) var isPaused = false

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
    }

    func take(_ world: World) {
        if jobs != world.jobs {
            jobs = world.jobs
            let new = jobs.filter { !$0.phase.isOver }
            if going != new { going = new }
        }
        if outcomes != world.outcomes { outcomes = world.outcomes }
        let mine = world.turns
        if turns != mine { turns = mine }
        if count != mine.count { count = mine.count }
        if fresh != world.fresh { fresh = world.fresh }
        if todos != world.todos { todos = world.todos }
        if news != world.news { news = world.news }
        if limit != world.limit { limit = world.limit }
        if isPaused != world.isPaused { isPaused = world.isPaused }
    }

    /// 일 하나를 펼친 것.
    public func page(job: Int) -> Shelf<JobPage> { nudges.shelf(wire, API.job(job), on: ["jobs", "done"]) }
    /// 그 일이 바꾼 것.
    public func changes(job: Int) -> Shelf<Changes> { nudges.shelf(wire, API.changes(job: job), on: []) }
    public func branches(job: Int) -> Shelf<[Branch]> { nudges.shelf(wire, API.branches(job: job), on: ["done"]) }
    public func pulls(job: Int) -> Shelf<[Pull]> { nudges.shelf(wire, API.pulls(job: job), on: ["done"]) }
}

extension Plop {
    // MARK: 내 차례에 답하기

    public func answer(_ ask: Ask, _ answer: Ask.Answer, note: String? = nil, fix: String? = nil) {
        act(API.answer(ask: ask.id, answer, note: note, fix: fix)) { $0.close(ask: ask.id) }
    }

    /// 스레드가 바라는 것에 답한다.
    public func answer(_ need: Need, in thread: Int, with act: Need.Act) {
        guard case .call(let call) = act.move else { return }
        self.act(call) { world in
            if let ask = need.ask { world.close(ask: ask) }
            if let check = need.check { world.finish(todo: check) }
            world.pending.removeAll { $0.id == thread }
        }
        threads.answered(thread, need)
    }

    public func answer(all asks: [Ask], allow: Bool) {
        let ids = asks.filter(\.canGroup).map(\.id)
        act(API.answer(asks: ids, allow: allow)) { world in ids.forEach { world.close(ask: $0) } }
    }

    public func check(_ todo: Todo, done: Bool = true) {
        act(API.check(todo: todo.id, done: done)) { world in
            if let i = world.todos.firstIndex(where: { $0.id == todo.id }) { world.todos[i].isDone = done }
        }
    }

    public func reply(to news: News, option: Int) {
        act(API.reply(message: news.id, option: option)) { $0.answered(news.id) }
    }

    public func reply(to news: News, _ text: String) {
        act(API.reply(message: news.id, text)) { $0.answered(news.id) }
    }

    public func read(_ news: News) {
        guard news.isUnread else { return }
        act(API.read(message: news.id)) { world in
            if let i = world.news.firstIndex(where: { $0.id == news.id }) { world.news[i].isUnread = false }
        }
    }

    public func readAllNews() {
        act(API.readAllMessages) { world in
            for i in world.news.indices { world.news[i].isUnread = false }
        }
    }

    // MARK: 일

    public func retry(job: Int) { act(API.retry(job: job)) { $0.set(job, .waiting(why: nil)) } }
    public func cancel(job: Int) { act(API.cancel(job: job)) { $0.set(job, .canceled) } }
    public func pause(job: Int) { act(API.pause(job: job)) }
    public func resume(job: Int) { act(API.resume(job: job)) }

    public func rate(job: Int, _ rate: Int) {
        act(API.rate(job: job, rate)) { world in
            for i in world.outcomes.indices where world.outcomes[i].job == job { world.outcomes[i].rate = rate }
        }
    }

    public func seen(job: Int) {
        act(API.seen(job: job)) { world in
            for i in world.outcomes.indices where world.outcomes[i].job == job { world.outcomes[i].isFresh = false }
        }
    }

    /// 다른 AI 에게 맡긴다. `again` 이면 처음부터.
    public func assign(job: Int, to seat: Engines.Seat, again: Bool = false) {
        act(API.assign(job: job, engine: seat.engine, model: seat.model, effort: seat.effort, again: again)) { world in
            guard let i = world.jobs.firstIndex(where: { $0.id == job }), let ai = AI(engine: seat.engine, model: seat.model) else { return }
            world.jobs[i].worker = Worker(ai: ai, model: seat.model, effort: seat.effort)
        }
    }

    public func pick(draft: String, of job: Int, note: String? = nil) {
        act(API.pick(job: job, draft: draft, note: note)) { world in
            for i in world.outcomes.indices where world.outcomes[i].job == job {
                world.outcomes[i].drafts?.picked = draft
                world.outcomes[i].drafts?.isOpen = false
            }
        }
    }

    public func moreDrafts(of job: Int, note: String? = nil) { act(API.moreDrafts(job: job, note: note)) }
    public func hold(_ on: Bool) { act(API.hold(on)) { $0.isPaused = on } }
    public func order(jobs: [Int]) { act(API.order(jobs: jobs)) }

    /// 결과 카드의 단추. 화면이 해야 할 일(열기, 쓰는 칸)은 돌려준다.
    @discardableResult
    public func press(_ next: Next, job: Int, thread: Int?) -> Next.Act? {
        switch next.act {
        case .again: retry(job: job)
        case .cancel: cancel(job: job)
        case .follow(let text): send(Line(text, thread: thread, job: job))
        case .call(let call): act(call)
        case .reply(let message, let option): act(API.reply(message: message, option: option)) { $0.answered(message) }
        case .check, .open, .web, .share, .write, .other: return next.act
        }
        return nil
    }

    public func merge(job: Int) { act(API.merge(job: job)) }
    public func drop(job: Int, deletesBranch: Bool = false) { act(API.drop(job: job, deletesBranch: deletesBranch)) }
    public func undoMerge(job: Int) { act(API.undoMerge(job: job)) }
    public func openPull(job: Int, title: String?, body: String?, isDraft: Bool) {
        act(API.openPull(job: job, title: title, body: body, isDraft: isDraft))
    }
}

/// 답한 뒤 본체가 할 일을 화면에서 먼저 해 두는 것.
nonisolated extension World {
    mutating func close(ask: Int) {
        let job = asks.first { $0.id == ask }?.job
        asks.removeAll { $0.id == ask }
        pending.removeAll { $0.need?.ask == ask }
        if let job, !asks.contains(where: { $0.job == job }) { set(job, .working(now: nil)) }
    }

    mutating func finish(todo: Int) {
        if let i = todos.firstIndex(where: { $0.id == todo }) { todos[i].isDone = true }
    }

    mutating func answered(_ message: Int) {
        guard let i = news.firstIndex(where: { $0.id == message }) else { return }
        news[i].isWaiting = false
        news[i].isUnread = false
    }

    mutating func set(_ job: Int, _ phase: Job.Phase) {
        if let i = jobs.firstIndex(where: { $0.id == job }) { jobs[i].phase = phase }
    }
}
