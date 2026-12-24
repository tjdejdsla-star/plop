import Foundation
import Observation
import PlopData

/// 스레드들: 작업실, 목록, 열어 둔 것.
@Observable public final class Threads {
    public private(set) var pending: [Chat] = []
    public private(set) var running: [Chat] = []
    /// 보내지 못한 말이 남아 있는 스레드.
    public private(set) var unsent: Set<Int> = []

    /// 작업실의 줄들. 고른 대로 이미 거르고 묶고 늘어놓았다.
    public let board = Board()
    public var piles: [Bench.Pile] { board.piles }

    public let bench: Shelf<[Bench]>
    /// 고정한 것과 요즘 것 예순 개. 아이폰의 서랍에 놓인다.
    public let recent: Shelf<[Chat]>
    public let archived: Shelf<[Chat]>
    public let trash: Shelf<Trash>

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges
    @ObservationIgnored let keep: Keep
    @ObservationIgnored private var open: [Int: Weak] = [:]
    /// 작업실이 오기 전에 봤다고 알린 스레드.
    @ObservationIgnored var told: Set<Int> = []
    @ObservationIgnored private var world = World()
    @ObservationIgnored private var sending: [Sending] = []
    @ObservationIgnored private let desk = Desk()

    private struct Weak { weak var chat: OpenChat? }
    /// 선반이 만들어질 때는 아직 `self` 가 없어서 사이에 둔다.
    private final class Desk { weak var threads: Threads? }

    init(_ wire: Wire, _ nudges: Nudges, _ keep: Keep) {
        self.wire = wire
        self.nudges = nudges
        self.keep = keep
        let desk = desk
        #if os(macOS)
        let news: Set<String> = ["bench", "inbox", "jobs"]
        #else
        let news: Set<String> = ["bench", "inbox"]
        #endif
        bench = nudges.shelf(wire, API.bench, on: news, keeps: true) { desk.threads?.arrive($0) }
        recent = nudges.shelf(wire, API.threads(limit: 60), on: ["bench", "inbox"], keeps: true)
        archived = nudges.shelf(wire, API.threads(archived: true, limit: 200), on: [])
        trash = nudges.shelf(wire, API.trash, on: [])
        desk.threads = self
        board.take(bench.value ?? [])
    }

    func take(_ world: World, sending: [Sending]) {
        if pending != world.pending { pending = world.pending }
        if running != world.running {
            running = world.running
            board.take(running: running)
        }
        let old = self.world
        self.world = world
        self.sending = sending
        let stuck = Set(sending.compactMap { if case .failed = $0.state { $0.line.thread } else { nil } })
        if unsent != stuck { unsent = stuck }
        for chat in chats() { chat.take(world, before: old, sending: sending) }
    }

    private func arrive(_ rows: [Bench]) {
        board.take(rows)
        for row in rows { open[row.id]?.chat?.take(row) }
    }

    func hear(_ stream: PlopData.Stream) {
        for chat in chats() { chat.hear(stream) }
    }

    private func chats() -> [OpenChat] {
        open = open.filter { $0.value.chat != nil }
        return open.values.compactMap(\.chat)
    }

    /// 스레드 하나를 연다. 같은 스레드를 두 곳에서 열면 같은 것을 함께 본다.
    public func open(_ id: Int) -> OpenChat {
        if let chat = open[id]?.chat { return chat }
        let known = (world.pending + world.running).first { $0.id == id }
        let row = bench.value?.first { $0.id == id }
        let chat = OpenChat(id, known: known, row: row, wire: wire, nudges: nudges, keep: keep)
        chat.take(world, before: world, sending: sending)
        open[id] = Weak(chat: chat)
        return chat
    }

    #if DEBUG
    /// 눌러 보는 도구가 본체를 처음 자료로 바꿨다. 열어 둔 스레드가 쓰다 만 말을 새 자료에 적지 않게 놓는다.
    public func forget() {
        for one in open.values { one.chat?.drop() }
        open = [:]
    }
    #endif

    func isFresh(_ id: Int) -> Bool { open[id]?.chat?.chat?.mark == .fresh }
    func refresh(_ id: Int) { open[id]?.chat?.detail.refresh() }
    func reload(_ id: Int) async { await open[id]?.chat?.detail.reload() }
    /// 열어 둔 스레드의 머리도 함께 바꿔 보인다. 열려 있지 않으면 할 일이 없다.
    func cover(_ id: Int, _ edit: @escaping (inout Chat) -> Void) -> Cover { open[id]?.chat?.cover(edit) ?? { _ in } }

    /// 그 일이 든 스레드.
    public func holding(job: Int) async -> Chat? { (try? await wire.ask(API.threads(of: job)))?.first }
    public func list(project: String?) -> Shelf<[Chat]> { nudges.shared(wire, API.threads(project: project ?? "-", limit: 200), on: ["inbox"]) }
}

/// 열어 둔 스레드 하나.
@Observable public final class OpenChat: Identifiable {
    public let id: Int
    /// 머리. 목록에서 알던 것을 먼저 보이고 온전한 것으로 바꾼다.
    public private(set) var chat: Chat?
    /// 위에서 아래로 그대로 그린다.
    public private(set) var items: [Item] = []
    public private(set) var sending: [Sending] = []
    /// 지금 도는 일. 없으면 nil.
    public private(set) var going: Int?
    /// 여러 AI 가 견주는 중이면 아직 끝나지 않은 일 모두. 멈추면 함께 멈춘다.
    public private(set) var racing: [Int] = []
    /// plop 이 쓰는 중인 답의 번호.
    public private(set) var answering: Int?
    public var canStop: Bool { going != nil || answering != nil }
    /// 쓰다 만 말. 다른 기기에서도 이어 쓴다.
    public private(set) var draft: String

    @ObservationIgnored let detail: Shelf<Detail>
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private var rev: Int
    /// 본체에 적혀 있는 것으로 아는 말, 마지막으로 적어 달라고 한 말.
    @ObservationIgnored private var kept: String
    @ObservationIgnored private var asked: String?
    @ObservationIgnored private var saving: Task<Void, Never>?
    @ObservationIgnored private var whole: Detail?
    @ObservationIgnored private var streams: [Int: PlopData.Stream] = [:]

    private final class Hook { weak var chat: OpenChat? }

    init(_ id: Int, known: Chat?, row: Bench?, wire: Wire, nudges: Nudges, keep: Keep) {
        self.id = id
        self.wire = wire
        chat = known
        draft = row?.draft ?? ""
        kept = row?.draft ?? ""
        rev = row?.rev ?? 0
        let hook = Hook()
        let query = API.thread(id)
        detail = nudges.shelf(wire, query, on: [], arrive: { hook.chat?.arrive($0) }, save: { keep.save(id, $0) })
        hook.chat = self
        Task { [detail] in
            if let old = await keep.recall(id, query.read) { detail.recall(old) }
        }
    }

    public var isLoading: Bool { detail.isLoading }
    public var fault: Fault? { detail.fault }
    /// 지금 보이는 것은 기기에 남겨 둔 마지막 모습이다.
    public var isRecalled: Bool { detail.isRecalled }
    /// 지웠거나 없는 스레드. 다시 물어도 같은 답이 온다.
    public var isGone: Bool {
        if case .refused(status: 404, _) = fault { items.isEmpty || isRecalled } else { false }
    }

    /// 보이는 동안 붙어 있는다.
    public func watch() async { await detail.watch() }
    /// 열지 않고 한 번만 읽는다(목록에서 메모를 고칠 때).
    public func know() async { await detail.reload() }

    private func arrive(_ new: Detail) {
        whole = new
        let said = new.items.compactMap(\.said)
        streams = streams.filter { id, _ in !said.contains { $0.id == id && $0.isDone } }
        draw()
    }

    private func draw() {
        guard let whole else { return }
        if chat != whole.chat { chat = whole.chat }
        var new: [Item] = []
        new.reserveCapacity(whole.items.count + 4)
        var line = DayLine()
        // 옛 본체는 같은 일을 맡긴 것으로 한 번, 도는 차례나 결과로 또 한 번 준다
        let told = Set(whole.items.compactMap(\.turn))
        var steps: [Int: [Step]] = [:]
        for var item in whole.items {
            if case .work(let work) = item, told.contains(work.job) {
                steps[work.job] = work.steps
                continue
            }
            // 멈춘 차례에는 단계가 안 온다. 맡길 때의 것에 어디까지 했는지가 적혀 있다
            if case .step(var run) = item, run.steps.isEmpty, let known = steps[run.job] {
                run.steps = known
                item = .step(run)
            }
            if let day = line.turn(to: item.at) { new.append(.day(day)) }
            new.append(streams.isEmpty ? item : flow(item))
        }
        new = whole.gather(new)
        if items != new { items = new }
        // 옛 모습에서 돌던 일은 지금도 도는지 모른다. 멈추기를 보이지 않는다
        let job = isRecalled ? nil : Self.going(new)
        if going != job { going = job }
        let race = isRecalled ? [] : Self.racing(new)
        if racing != race { racing = race }
        let writes = isRecalled ? nil : new.last?.said.flatMap { !$0.isMine && !$0.isDone ? $0.id : nil }
        if answering != writes { answering = writes }
    }

    private static func racing(_ items: [Item]) -> [Int] {
        for case .race(let race) in items.reversed() { return race.going }
        return []
    }

    private static func going(_ items: [Item]) -> Int? {
        for item in items.reversed() {
            switch item {
            case .step(let run): return run.hasFailed || run.state == .failed || run.state == .done ? nil : run.job
            case .work(let work) where work.phase == .working: return work.job
            case .race(let race): return race.going.first
            case .result: return nil
            default: continue
            }
        }
        return nil
    }

    /// 쓰는 중인 답을 지금까지 온 글로 바꾼다.
    private func flow(_ item: Item) -> Item {
        guard case .said(var said) = item, !said.isDone, let id = said.id, let stream = streams[id] else { return item }
        said.text = stream.text
        said.isDone = stream.isDone
        said.hasFailed = stream.hasFailed
        return .said(said)
    }

    func hear(_ stream: PlopData.Stream) {
        let isMine = stream.thread == id || whole?.items.contains { $0.id == "talk:\(stream.id)" } == true
        guard isMine else { return }
        let isNew = streams[stream.id] == nil && whole?.items.contains { $0.id == "talk:\(stream.id)" } != true
        streams[stream.id] = stream
        draw()
        if isNew || stream.isDone { detail.touch() }
    }

    /// 이 스레드와 상관있는 것이 달라졌을 때만 다시 가져온다.
    func take(_ world: World, before old: World, sending: [Sending]) {
        let mine = sending.filter { $0.line.thread == id }
        if self.sending != mine { self.sending = mine }
        let (was, now) = (old.card(id), world.card(id))
        if whole == nil, let now, chat != now { chat = now }
        let jobs = Set(whole?.items.compactMap(\.job) ?? [])
        if was != now || old.part(jobs) != world.part(jobs) { detail.touch() }
    }

    /// 머리를 먼저 바꿔 보인다. 온전한 것이 아직 없으면 알던 머리에만 한다.
    func cover(_ edit: @escaping (inout Chat) -> Void) -> Cover {
        if whole == nil, var head = chat {
            edit(&head)
            chat = head
        }
        return detail.cover { edit(&$0.chat) }
    }

    // MARK: 쓰다 만 말

    /// 다른 기기에서 쓴 말이 닿았다. 여기서 고치는 중이면 두고, 아니면 받는다.
    func take(_ row: Bench) {
        guard row.rev > rev, saving == nil else { return }
        rev = row.rev
        kept = row.draft
        if draft != row.draft { draft = row.draft }
    }

    /// 한 글자마다 부른다. 멈춘 뒤에 한 번만 보낸다. 보내는 동안 또 쳤으면 그 답을 받고 이어서 보낸다.
    /// 가는 중인 것을 그만두면 본체가 받았는지 모르게 되어, 보내고 비운 칸에 그 글이 돌아온다.
    public func write(_ text: String) {
        guard draft != text else { return }
        draft = text
        guard saving == nil else { return }
        saving = Task {
            while draft != kept {
                let text = draft
                try? await Task.sleep(for: .milliseconds(800))
                guard !Task.isCancelled else { break }
                guard draft == text else { continue }
                guard await save(text) else { break }
            }
            saving = nil
        }
    }

    #if DEBUG
    func drop() {
        saving?.cancel()
        draft = kept
    }
    #endif

    private func save(_ text: String) async -> Bool {
        do throws(Fault) {
            rev = try await wire.ask(API.draft(thread: id, text, rev: rev))
            kept = text
        } catch .refused(status: 409, say: _) {
            guard let row = try? await wire.ask(API.bench).first(where: { $0.id == id }) else { return false }
            rev = row.rev
            kept = row.draft
            // 다른 기기가 먼저 썼다. 여기서 비어 있으면 그 글을 받고, 아니면 내 글이 새것이다. 답을 잃은 내 글이면 비운 것이 새것이다
            if draft.isEmpty, row.draft != asked { draft = row.draft }
        } catch {
            asked = text
            return false
        }
        asked = text
        return true
    }
}

extension Item {
    var said: Said? {
        if case .said(let said) = self { said } else { nil }
    }

    /// 도는 차례나 결과로 보이는 일.
    var turn: Int? {
        if case .work = self { nil } else { job }
    }

    var job: Int? {
        switch self {
        case .work(let w): w.job
        case .step(let r): r.job
        case .result(let f): f.job
        default: nil
        }
    }
}

nonisolated extension World {
    func card(_ thread: Int) -> Chat? { pending.first { $0.id == thread } ?? running.first { $0.id == thread } }

    /// 이 일들에 대한 것만.
    func part(_ ids: Set<Int>) -> [Part] {
        guard !ids.isEmpty else { return [] }
        return jobs.filter { ids.contains($0.id) }.map(Part.job) + asks.filter { $0.job.map(ids.contains) ?? false }.map(Part.ask)
            + outcomes.filter { $0.job.map(ids.contains) ?? false }.map { .done($0.id) }
    }

    enum Part: Equatable {
        case job(Job)
        case ask(Ask)
        case done(Int)
    }
}
