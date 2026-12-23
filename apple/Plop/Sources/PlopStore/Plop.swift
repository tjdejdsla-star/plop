import Foundation
import Observation
import PlopData

/// 컴퓨터 한 대의 plop. 화면이 보는 것과 누르는 것이 모두 여기서 시작한다.
///
///     @Environment(Plop.self) private var plop
///     ForEach(plop.work.turns) { … }                 // 보는 것: 이미 거르고 늘어놓은 값
///     plop.answer(ask, .allow(.once))                // 누르는 것: 화면이 먼저 바뀌고, 안 되면 되돌아온다
@Observable public final class Plop: Identifiable {
    /// 본체와 이어져 있나.
    public enum Reach: Sendable, Hashable { case joining, live, away, unpaired }

    public let id: String
    public let name: String
    public private(set) var reach = Reach.joining
    /// 아래에 잠깐 띄우는 한 마디.
    public internal(set) var word: Word?

    public let home: Home
    public let work: Work
    public let threads: Threads
    public let memos: Memos
    public let projects: Projects
    public let auto: Auto
    public let settings: Settings
    public let search: Search
    public let files: Files
    public let media: Loader

    /// 본체가 지금 알리라고 한 것을 받는 곳(Mac 알림).
    @ObservationIgnored public var ring: (Ring) -> Void = { _ in }

    @ObservationIgnored let wire: Wire
    @ObservationIgnored private var live: Live?
    @ObservationIgnored private let cache: Cache
    @ObservationIgnored private let nudges = Nudges()
    /// 본체가 말한 것. 화면이 보는 것은 여기에 `guesses` 를 덧씌운 것이다.
    @ObservationIgnored private(set) var truth: World
    @ObservationIgnored private var guesses: [(id: Int, edit: (inout World) -> Void)] = []
    @ObservationIgnored private var last = 0
    /// 아직 쓰는 중인 답. 소식 한 칸이 새로 와도 쓰던 글이 되돌아가지 않게 따로 든다.
    @ObservationIgnored private var streams: [Int: PlopData.Stream] = [:]
    @ObservationIgnored let outbox: Outbox
    @ObservationIgnored let undos = Undos()
    @ObservationIgnored var hush: Task<Void, Never>?

    /// `folder` 에 마지막으로 본 것과 못 보낸 말을 남긴다. nil 이면 남기지 않는다.
    public init(id: String, name: String, over transport: any Transport, keeping folder: URL? = nil) {
        self.id = id
        self.name = name
        let wire = Wire(transport)
        let cache = Cache(folder?.appending(path: "last.json"))
        let raw = cache.load()
        self.wire = wire
        self.cache = cache
        truth = raw.world
        outbox = Outbox(Box(file: folder?.appending(path: "unsent.json")))
        home = Home()
        work = Work(wire, nudges)
        threads = Threads(wire, nudges)
        memos = Memos(wire, nudges)
        projects = Projects(wire, nudges)
        auto = Auto(wire, nudges)
        settings = Settings(wire, nudges)
        search = Search(wire)
        files = Files(wire, nudges)
        media = Loader(transport)
        live = Live(transport, from: raw, save: { cache.save($0) }) { [weak self] in self?.hear($0) }
        draw()
    }

    // MARK: 켜고 끄기

    /// 보이기 시작했다. 이미 이어져 있으면 끊긴 데가 없는지만 본다.
    public func wake() {
        guard let live else { return }
        Task { await live.start() }
    }

    /// 폰이 뒤로 갔다. 줄을 놓고, 되돌리기를 기다리던 것은 지금 보낸다.
    public func rest() async {
        await commit()
        await live?.stop()
        cache.flush()
    }

    /// 이 컴퓨터를 더 쓰지 않는다. 남겨 둔 것도 지운다.
    public func forget() async {
        await live?.stop()
        live = nil
        cache.erase()
        outbox.erase()
    }

    // MARK: 소식

    private func hear(_ event: Live.Event) {
        switch event {
        case .world(let world, let keys):
            truth = world
            streams = streams.filter { id, _ in world.talk.contains { $0.id == id && !$0.isDone } }
            draw()
            nudges.touch(keys)
        case .stream(let stream):
            streams[stream.id] = stream
            draw()
            threads.hear(stream)
        case .route(let route):
            home.hear(route)
        case .bench:
            nudges.touch(["bench"])
        case .ring(let ring):
            self.ring(ring)
        case .reach(let new):
            guard reach != new else { return }
            reach = new
            if new == .live {
                nudges.touchFailed()
                Task { await sendWaiting() }
            }
        }
    }

    // MARK: 먼저 보이기

    /// 본체의 답을 기다리지 않고 바꿔 보인다.
    func guess(_ edit: @escaping (inout World) -> Void) -> Int {
        last += 1
        guesses.append((last, edit))
        draw()
        return last
    }

    /// `keeps` 면 본체가 받은 것이다. 소식이 올 때까지 바뀐 채로 둔다.
    func unguess(_ id: Int, keeps: Bool) {
        guard let i = guesses.firstIndex(where: { $0.id == id }) else { return }
        let edit = guesses.remove(at: i).edit
        if keeps { edit(&truth) }
        draw()
    }

    /// 지금 보일 것을 가게마다 나눠 준다. 가게는 달라진 것만 바꾼다.
    func draw() {
        var seen = truth
        for guess in guesses { guess.edit(&seen) }
        for i in seen.talk.indices where !seen.talk[i].isDone {
            if let stream = streams[seen.talk[i].id], stream.text.count >= seen.talk[i].text.count {
                seen.talk[i].text = stream.text
                seen.talk[i].isDone = stream.isDone
                seen.talk[i].hasFailed = stream.hasFailed
            }
        }
        home.take(seen, sending: outbox.lines)
        work.take(seen)
        threads.take(seen, sending: outbox.lines)
        memos.take(seen)
        auto.take(seen)
        settings.take(seen)
    }
}

/// 달라졌다는 소식을, 그것을 보고 있는 선반에만 전한다.
final class Nudges {
    private struct Entry {
        weak var shelf: AnyObject?
        var keys: Set<String>
        var touch: () -> Void
        var isFailed: () -> Bool
    }
    private var entries: [Entry] = []

    /// 선반을 만들어 이어 둔다. `keys` 는 이 선반이 귀를 기울이는 본체의 칸.
    func shelf<T>(_ wire: Wire, _ query: Query<T>, on keys: Set<String>, arrive: @escaping (T) -> Void = { _ in }) -> Shelf<T> {
        let shelf = Shelf(wire, query, arrive: arrive)
        entries.removeAll { $0.shelf == nil }
        entries.append(
            Entry(shelf: shelf, keys: keys, touch: { [weak shelf] in shelf?.touch() }, isFailed: { [weak shelf] in shelf?.fault != nil }))
        return shelf
    }

    func touch(_ keys: Set<String>) {
        for entry in entries where !entry.keys.isDisjoint(with: keys) { entry.touch() }
    }

    /// 다시 이어졌다. 못 가져왔던 것을 다시 가져온다.
    func touchFailed() {
        for entry in entries where entry.isFailed() { entry.touch() }
    }
}
