import Foundation
import Observation
import PlopData

/// 스레드들: 작업실, 목록, 열어 둔 것.
@Observable public final class Threads {
    public private(set) var pending: [Chat] = []
    public private(set) var running: [Chat] = []

    /// 작업실의 줄들. 고른 묶음대로 이미 나누어 늘어놓았다.
    public private(set) var piles: [Bench.Pile] = []
    public var group = Bench.Group.none { didSet { if group != oldValue { pile() } } }

    public let bench: Shelf<[Bench]>
    public let archived: Shelf<[Chat]>
    public let trash: Shelf<Trash>

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges
    @ObservationIgnored private var open: [Int: Weak] = [:]
    @ObservationIgnored private var world = World()
    @ObservationIgnored private var sending: [Sending] = []
    @ObservationIgnored private let desk = Desk()
    /// 열린 스레드에 나타난 말들. 보내는 줄에서 걷는다.
    @ObservationIgnored var arrived: (Set<Int>) -> Void = { _ in }

    private struct Weak { weak var chat: OpenChat? }
    /// 선반이 만들어질 때는 아직 `self` 가 없어서 사이에 둔다.
    private final class Desk { weak var threads: Threads? }

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        let desk = desk
        bench = nudges.shelf(wire, API.bench, on: ["bench", "inbox"], keeps: true) { desk.threads?.pile($0) }
        archived = nudges.shelf(wire, API.threads(archived: true, limit: 200), on: [])
        trash = nudges.shelf(wire, API.trash, on: [])
        desk.threads = self
        pile()
    }

    private func pile(_ rows: [Bench]? = nil) {
        let new = Bench.piles(rows ?? bench.value ?? [], by: group)
        if piles != new { piles = new }
    }

    func take(_ world: World, sending: [Sending]) {
        if pending != world.pending { pending = world.pending }
        if running != world.running { running = world.running }
        let old = self.world
        self.world = world
        self.sending = sending
        for chat in chats() { chat.take(world, before: old, sending: sending) }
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
        let chat = OpenChat(id, known: known, row: row, wire: wire, nudges: nudges) { [weak self] in self?.arrived($0) }
        chat.take(world, before: world, sending: sending)
        open[id] = Weak(chat: chat)
        return chat
    }

    func refresh(_ id: Int) { open[id]?.chat?.detail.refresh() }
    /// 열어 둔 스레드의 머리도 함께 바꿔 보인다. 열려 있지 않으면 할 일이 없다.
    func cover(_ id: Int, _ edit: @escaping (inout Chat) -> Void) -> Cover { open[id]?.chat?.cover(edit) ?? { _ in } }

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
    /// 쓰다 만 말. 다른 기기에서도 이어 쓴다.
    public private(set) var draft: String

    @ObservationIgnored let detail: Shelf<Detail>
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private var rev: Int
    @ObservationIgnored private var saving: Task<Void, Never>?
    @ObservationIgnored private var whole: Detail?
    @ObservationIgnored private var streams: [Int: PlopData.Stream] = [:]
    @ObservationIgnored private let arrived: (Set<Int>) -> Void

    private final class Hook { weak var chat: OpenChat? }

    init(_ id: Int, known: Chat?, row: Bench?, wire: Wire, nudges: Nudges, arrived: @escaping (Set<Int>) -> Void) {
        self.id = id
        self.wire = wire
        self.arrived = arrived
        chat = known
        draft = row?.draft ?? ""
        rev = row?.rev ?? 0
        let hook = Hook()
        detail = nudges.shelf(wire, API.thread(id), on: []) { hook.chat?.arrive($0) }
        hook.chat = self
    }

    public var isLoading: Bool { detail.isLoading }
    public var fault: Fault? { detail.fault }

    /// 보이는 동안 붙어 있는다.
    public func watch() async { await detail.watch() }

    private func arrive(_ new: Detail) {
        whole = new
        let said = new.items.compactMap(\.said)
        streams = streams.filter { id, _ in !said.contains { $0.id == id && $0.isDone } }
        draw()
        // 본체에 적힌 말은 보내는 줄에서 뺀다. 같은 순간에 바꿔야 두 번 보이거나 사라져 보이지 않는다
        let talks = Set(said.map(\.id))
        sending.removeAll { if case .sent(let talk?) = $0.state { talks.contains(talk) } else { false } }
        arrived(talks)
    }

    private func draw() {
        guard let whole else { return }
        if chat != whole.chat { chat = whole.chat }
        let new = streams.isEmpty ? whole.items : whole.items.map(flow)
        if items != new { items = new }
    }

    /// 쓰는 중인 답을 지금까지 온 글로 바꾼다.
    private func flow(_ item: Item) -> Item {
        guard case .said(var said) = item, !said.isDone, let stream = streams[said.id] else { return item }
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

    /// 한 글자마다 부른다. 멈춘 뒤에 한 번만 보낸다.
    public func write(_ text: String) {
        guard draft != text else { return }
        draft = text
        saving?.cancel()
        saving = Task {
            try? await Task.sleep(for: .milliseconds(800))
            guard !Task.isCancelled else { return }
            await save()
        }
    }

    private func save() async {
        let text = draft
        do throws(Fault) {
            rev = try await wire.ask(API.draft(thread: id, text, rev: rev))
        } catch .refused(status: 409, say: _) {
            // 다른 기기가 먼저 썼다. 여기서 비어 있으면 그 글을 받고, 아니면 내 글이 새것이다
            guard let row = try? await wire.ask(API.bench).first(where: { $0.id == id }) else { return }
            rev = row.rev
            if draft.isEmpty { draft = row.draft } else if draft == text { _ = try? await wire.ask(API.draft(thread: id, text, rev: rev)) }
        } catch {}
    }
}

extension Item {
    var said: Said? {
        if case .said(let said) = self { said } else { nil }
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
