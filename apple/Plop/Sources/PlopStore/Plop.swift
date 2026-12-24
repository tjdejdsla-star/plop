import Foundation
import Observation
import PlopData

/// 컴퓨터 한 대의 plop. 화면이 보는 것과 누르는 것이 모두 여기서 시작한다.
///
///     @Environment(Plop.self) private var plop
///     ForEach(plop.work.turns) { … }                 // 보는 것: 이미 거르고 늘어놓은 값
///     plop.press(turn.need.acts[0], on: turn)        // 누르는 것: 화면이 먼저 바뀌고, 안 되면 되돌아온다
@Observable public final class Plop: Identifiable {
    /// 본체와 이어져 있나.
    public enum Reach: Sendable, Hashable { case joining, live, away, unpaired }

    public let id: String
    public let name: String
    public private(set) var reach = Reach.joining
    /// 아래에 잠깐 띄우는 한 마디.
    public internal(set) var word: Word?
    /// 스레드를 정하지 않고 보낸 말이 어느 스레드가 됐는지(`Line.id` 로). 새 스레드 화면이 보고 그리로 옮겨 간다.
    public internal(set) var landed: [String: Int] = [:]
    /// 마지막에 나눠 맡긴 스레드들. Mac 은 이것을 탭으로 편다.
    public internal(set) var spread: [Int] = []
    /// 스레드를 정하지 않고 보낸 말에 답하는 말의 번호(`Line.id` 로). 물음은 스레드가 되지 않고 여기에 답만 온다.
    var replies: [String: Int] = [:]
    /// 스레드를 정하지 않고 보냈다가 안 된 말과 그 까닭(`Line.id` 로).
    public internal(set) var refused: [String: String] = [:]
    /// 다른 컴퓨터가 받은 말과 그 컴퓨터의 이름(`Line.id` 로). 답도 스레드도 그쪽에 생긴다.
    public internal(set) var handed: [String: String] = [:]
    /// 어느 스레드가 될지 아직 모르는 말들. 본체의 말 번호로 그 줄의 `Line.id`.
    @ObservationIgnored var landing: [Int: String] = [:]

    public let home: Home
    public let sorting: Sorting
    public let work: Work
    public let threads: Threads
    public let memos: Memos
    public let projects: Projects
    public let auto: Auto
    public let settings: Settings
    public let search: Search
    public let files: Files
    public let media: Loader
    public let pens = Pens()
    public let presence: Presence
    /// 읽다 나온 대화의 자리: 맨 위에 걸려 있던 줄과 그 줄의 어디쯤(0…1).
    @ObservationIgnored public var spots: [Target: (id: String, depth: Double)] = [:]

    /// 본체가 지금 알리라고 한 것을 받는 곳(Mac 알림).
    @ObservationIgnored public var ring: (Ring) -> Void = { _ in }
    /// 보이는 것이 달라질 때마다 그 모두를 받는 곳(위젯, 실시간 현황, 배지).
    @ObservationIgnored public var shown: (World) -> Void = { _ in }

    @ObservationIgnored let wire: Wire
    @ObservationIgnored let outbox: Outbox
    @ObservationIgnored let order = Order()
    @ObservationIgnored var deed: Deed?
    @ObservationIgnored var back: Back?
    @ObservationIgnored var sweep: Task<Void, Never>?
    @ObservationIgnored var hush: Task<Void, Never>?
    @ObservationIgnored var words = 0

    @ObservationIgnored private var live: Live?
    @ObservationIgnored private var isShown = false
    /// 내 차례에 답한 것이 잘 받아들여질 때마다 하나씩 는다. 로고가 이것을 보고 한 번 눌렸다 돌아온다.
    public internal(set) var cheers = 0
    /// 방금 새로 생긴 일. 창이 아래 알림 줄로 말한다.
    public internal(set) var happened: Happening?
    /// 이어진 뒤 첫 소식까지 받았다(`reach` 는 줄이 열린 때부터 이어진 것으로 친다). 비어 있다고 말해도 되는 때다.
    public private(set) var isTold = false
    /// 이 컴퓨터의 것을 한 번이라도 봤다(지난번에 남긴 것도 친다). 닿지 않아도 보일 것이 있다.
    public private(set) var hasSeen: Bool
    @ObservationIgnored private let cache: Cache
    /// 앱 밖에서 맡은 것이 놓이는 자리.
    @ObservationIgnored let tray: Tray
    @ObservationIgnored var collecting: Set<String> = []
    @ObservationIgnored private let nudges: Nudges
    /// 본체가 말한 것. 화면이 보는 것은 여기에 `guesses` 를 덧씌운 것이다.
    @ObservationIgnored private var truth: World
    @ObservationIgnored private var guesses: [(id: Int, edit: (inout World) -> Void)] = []
    @ObservationIgnored private var last = 0
    /// 아직 쓰는 중인 답. 소식 한 칸이 새로 와도 쓰던 글이 되돌아가지 않게 따로 든다.
    @ObservationIgnored private var streams: [Int: PlopData.Stream] = [:]

    /// `folder` 에 마지막으로 본 것과 못 보낸 말을 남긴다. nil 이면 남기지 않는다.
    public init(id: String, name: String, over transport: any Transport, keeping folder: URL? = nil) {
        self.id = id
        self.name = name
        let wire = Wire(transport)
        let cache = Cache(folder?.appending(path: Self.file))
        let raw = Raw(cache.state)
        let nudges = Nudges(cache)
        self.wire = wire
        self.cache = cache
        self.nudges = nudges
        truth = raw.world
        hasSeen = !cache.state.isEmpty
        tray = Tray(in: folder)
        outbox = Outbox(Box(file: folder?.appending(path: "unsent.json")))
        presence = Presence(wire)
        home = Home()
        sorting = Sorting(home)
        work = Work(wire, nudges)
        threads = Threads(wire, nudges, Keep(folder?.appending(path: "threads")))
        memos = Memos(wire, nudges)
        projects = Projects(wire, nudges)
        auto = Auto(wire, nudges)
        settings = Settings(wire, nudges)
        let lists = (threads.bench, projects.cards, memos.page, auto.addons)
        search = Search(wire, Search.Lists(
            threads: { lists.0.value ?? [] }, projects: { lists.1.value ?? [] }, memos: { lists.2.value?.items ?? [] },
            addons: { (lists.3.value ?? []).filter { !$0.isBuiltIn } }))
        files = Files(wire, nudges)
        media = Loader(transport, keeping: folder?.appending(path: "drawn"))
        live = Live(transport, from: raw, save: { cache.save(state: $0) }) { [weak self] in self?.hear($0) }
        draw()
    }

    deinit {
        // 가게가 사라졌는데 줄만 남아 있지 않게
        Task { [live] in await live?.stop() }
    }

    /// 마지막으로 본 것. 앱이 떠 있지 않을 때도 위젯과 알림이 읽는다.
    public nonisolated static func last(in folder: URL) -> World { Raw(Cache(folder.appending(path: file)).state).world }

    private nonisolated static let file = "last.json"

    // MARK: 켜고 끄기

    /// 보이기 시작했다. 이미 이어져 있으면 살아 있는지만 본다. `isNewPath` 면 앞의 줄은 죽은 것으로 친다.
    public func wake(isNewPath: Bool = false) {
        guard let live else { return }
        isShown = true
        Task { [road = wire.transport] in
            await road.wake()
            await live.start(afresh: isNewPath)
        }
    }

    /// 폰이 뒤로 갔다. 줄을 놓고, 되돌리기를 기다리던 것은 지금 보낸다.
    public func rest() async {
        isShown = false
        await presence.stop(saying: reach == .live)
        await commit()
        // 기다리던 것을 보내는 사이 다시 보이기 시작했으면 줄을 놓지 않는다
        guard !isShown else { return }
        await live?.stop()
        // 다시 깰 때 새 소식이 왔는지 헤아리게
        if reach == .live { reach = .joining }
        isTold = false
        cache.flush()
        threads.keep.flush()
        await wire.transport.sleep()
        if isShown { wake() }
    }

    /// 이 컴퓨터를 더 쓰지 않는다. 남겨 둔 것도 지운다.
    public func forget() async {
        isShown = false
        await presence.stop(saying: reach == .live)
        await live?.stop()
        await wire.transport.sleep()
        live = nil
        cache.erase()
        threads.keep.erase()
        outbox.erase()
        media.drawn.erase()
    }

    // MARK: 소식

    private func hear(_ event: Live.Event) {
        switch event {
        // 본체가 바쁘면 첫 소식이 늦게 온다. 다른 것은 다 보이는데 "연결하는 중"으로 남지 않게 열린 때부터 이어진 것으로 친다
        case .opened: if reach != .live { reach = .live }
        case .joined(let world, let keys):
            if !keys.isEmpty { take(world) }
            if !isTold { isTold = true }
            nudges.touchAll()
            collect()
            sendNext()
        case .world(let world, let keys):
            take(world)
            nudges.touch(keys)
        case .stream(let stream):
            streams[stream.id] = stream
            draw()
            threads.hear(stream)
        case .route(let route):
            home.hear(route)
            sorting.hear(route)
        case .bench: nudges.touch(["bench"])
        case .ring(let ring): self.ring(ring)
        case .lost(let new): if reach != new { reach = new }
        }
    }

    private func take(_ world: World) {
        // 처음 받은 것은 새로 생긴 일이 아니다
        if isTold { note(from: truth, to: world) }
        truth = world
        if !hasSeen { hasSeen = true }
        streams = streams.filter { id, _ in world.talk.contains { $0.id == id && !$0.isDone } }
        outbox.drop(seen: Set(world.talk.map(\.id)))
        land()
        draw()
    }

    /// 말이 어느 스레드로 갔는지는 AI 가 정한 다음 소식으로 온다.
    func land() {
        guard !landing.isEmpty else { return }
        for talk in truth.talk {
            guard let line = landing[talk.id], let thread = talk.place?.id else { continue }
            landing[talk.id] = nil
            landed[line] = thread
        }
    }

    /// 홈에 이미 본체의 말로 보인다. 소식이 답보다 먼저 오기도 한다.
    func isTold(_ talk: Int) -> Bool { truth.talk.contains { $0.id == talk } }

    /// 날이 바뀌었다. "오늘"이 "어제"가 된다.
    func turnDay() {
        home.turnDay()
        threads.board.turnDay()
        // 스레드와 알림함의 날짜 구분선은 답을 읽을 때 만든다. 보고 있는 것만 다시 묻는다
        nudges.touchAll()
    }

    // MARK: 먼저 보이기

    /// 본체의 답을 기다리지 않고 바꿔 보인다. 끝맺을 때까지는 소식이 와도 그 위에 덧씌운다.
    func guess(_ edit: @escaping (inout World) -> Void) -> Cover {
        last += 1
        let id = last
        guesses.append((id, edit))
        draw()
        return { [weak self] keeps in self?.settle(id, keeps: keeps) }
    }

    private func settle(_ id: Int, keeps: Bool) {
        guard let guess = guesses.first(where: { $0.id == id }) else { return }
        guard keeps else { return unguess(id) }
        guess.edit(&truth)
        // 본체가 받기 바로 앞에 떠난 소식이 뒤늦게 올 수 있다. 잠깐은 덧씌운 채로 둬서 옛 모습이 비치지 않게 한다
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(1))
            self?.unguess(id)
        }
    }

    private func unguess(_ id: Int) {
        guesses.removeAll { $0.id == id }
        draw()
    }

    /// 지금 보일 것을 가게마다 나눠 준다. 가게는 달라진 것만 바꾼다.
    func draw() {
        var seen = truth
        for guess in guesses { guess.edit(&seen) }
        if !streams.isEmpty {
            for i in seen.talk.indices where !seen.talk[i].isDone {
                guard let stream = streams[seen.talk[i].id], stream.text.utf8.count >= seen.talk[i].text.utf8.count else { continue }
                seen.talk[i].text = stream.text
                seen.talk[i].isDone = stream.isDone
                seen.talk[i].hasFailed = stream.hasFailed
            }
        }
        home.take(seen, sending: outbox.lines)
        work.take(seen)
        watchHolds()
        threads.take(seen, sending: outbox.lines)
        projects.take(sending: outbox.lines)
        memos.take(seen)
        auto.take(seen)
        search.take(seen.bookings)
        settings.take(seen)
        shown(seen)
    }
}
