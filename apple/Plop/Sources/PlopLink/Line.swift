import CryptoKit
import Dispatch
import Foundation
import PlopData

/// 컴퓨터와 이어진 잠긴 줄 하나. 요청 여럿이 번호를 달고 함께 쓴다.
///
/// 잠근 차례와 보낸 차례가 같아야 풀리므로, 웹소켓이 도는 queue 를 그대로 제 자리로 삼는다.
actor Line {
    enum News: Sendable {
        /// 하던 요청이 모두 끝났다
        case idle
        /// 망이 사라졌다. 곧 돌아오지 않으면 끊는다
        case shaky
        /// 더 나은 망이 생겼다
        case better
        case ended(End)
    }

    /// 컴퓨터는 한꺼번에 32개까지 받는다.
    private static let most = 30
    /// 아직 나가지 못한 것이 이만큼이면 몸을 더 보내지 않는다. 큰 파일을 보내는 사이에도 작은 요청이 끼어들 수 있게.
    private static let crowd = 256 << 10

    nonisolated let way: Way
    nonisolated let hello: Hello
    nonisolated let news: AsyncStream<News>
    nonisolated let born = ContinuousClock.now
    nonisolated var unownedExecutor: UnownedSerialExecutor { wire.queue.asUnownedSerialExecutor() }

    nonisolated private let wire: Wire
    private let pace: Pace
    private let tell: AsyncStream<News>.Continuation
    private let timer: any DispatchSourceTimer
    private var backlog: Backlog?
    private var tx: Lock
    private var rx: Lock

    private var asks: [UInt32: Ask] = [:]
    private var last: UInt32 = 0
    private var taking = false
    private var leaving = false
    private(set) var end: End?
    /// 나가려고 줄에 선 크기
    private var flying = 0

    private var heard = ContinuousClock.now
    private var spoke = ContinuousClock.now
    private var used = ContinuousClock.now
    /// 지금까지 보낸 크기, 물었을 때까지의 크기, 저쪽에 닿은 것이 확실한 크기
    private var total = 0, marked = 0, landed = 0
    /// 살아 있는지 물은 때. 무엇이든 들리면 비운다
    private var asked: ContinuousClock.Instant?
    private var lame: ContinuousClock.Instant?

    private var room: [CheckedContinuation<Void, Never>] = []
    private var pongs: [Once<Void>] = []
    private var pushed: [Once<Void>] = []
    private var over: [CheckedContinuation<Void, Never>] = []

    init(_ wire: Wire, way: Way, hello: Hello, tx: SymmetricKey, rx: SymmetricKey, pace: Pace) {
        (self.wire, self.way, self.hello, self.pace) = (wire, way, hello, pace)
        self.tx = Lock(tx)
        self.rx = Lock(rx)
        (news, tell) = AsyncStream.makeStream()
        timer = DispatchSource.makeTimerSource(queue: wire.queue)
    }

    /// 만든 뒤 한 번. 듣기 시작한다.
    func begin() {
        backlog = Backlog { [weak self] in self?.on { $0.listen() } }
        timer.setEventHandler { [weak self] in self?.now { $0.tick() } }
        timer.activate()
        wire.watch { [weak self] viable in
            self?.now { $0.network(viable) }
        } better: { [weak self] in
            self?.now { _ = $0.tell.yield(.better) }
        }
        listen()
        plan()
    }

    isolated deinit {
        timer.cancel()
        tell.finish()
    }

    /// 이미 queue 위에 있을 때(되부름).
    nonisolated private func now(_ work: @Sendable (isolated Line) -> Void) {
        assumeIsolated { work($0) }
    }

    /// 어디서든.
    nonisolated private func on(_ work: @escaping @Sendable (isolated Line) -> Void) {
        wire.queue.async { self.assumeIsolated { work($0) } }
    }

    // MARK: 요청

    /// 요청을 보내고 답의 머리말까지 기다린다. whole 이면 몸이 다 올 때까지 기다리는 시간을 잰다.
    func ask(_ call: Call, whole: Bool) async throws -> Answer {
        last &+= 1
        let id = last
        return try await withTaskCancellationHandler {
            try await turn(until: .now + .seconds(call.patience))
            guard let backlog else { throw Cut(reached: false) }
            let pipe = Pipe(backlog) { [weak self] in self?.quit(id) }
            let ask = Ask(pipe, patience: .seconds(call.patience), whole: whole)
            asks[id] = ask
            do { try await upload(call, id, ask) } catch { close(id, ask, error) }
            plan()
            let head = try await ask.head()
            return Answer(status: head.status, headers: head.headers, body: pipe)
        } onCancel: { [weak self] in
            self?.quit(id)
        }
    }

    /// 한꺼번에 열어 둘 수 있는 수를 넘으면 자리가 날 때까지 기다린다.
    private func turn(until late: ContinuousClock.Instant) async throws {
        while end == nil, !leaving, asks.count >= Self.most {
            try Task.checkCancellation()
            guard .now < late else { throw Fault.away }
            await withCheckedContinuation {
                room.append($0)
                plan()
            }
        }
        try Task.checkCancellation()
        if end != nil || leaving { throw Cut(reached: false) }
    }

    private func upload(_ call: Call, _ id: UInt32, _ ask: Ask) async throws {
        let body = call.body ?? Data()
        ask.reached = body.isEmpty
        try say(.ask(id, call))
        var at = body.startIndex
        while at < body.endIndex {
            while flying > Self.crowd, end == nil, asks[id] != nil {
                await withCheckedContinuation { room.append($0) }
            }
            guard asks[id] != nil else { return }  // 다 보내기 전에 답이 왔거나, 끊겼거나, 그만두었다
            let to = body.index(at, offsetBy: Frame.most, limitedBy: body.endIndex) ?? body.endIndex
            ask.reached = to == body.endIndex
            try speak(Frame.piece(id, body[at..<to]))
            ask.touch(slack)
            at = to
        }
    }

    /// 요청 하나를 그만둔다. 읽던 쪽이 놓았거나 기다리던 쪽이 떠났다.
    nonisolated func quit(_ id: UInt32) {
        on {
            $0.drop(id, CancellationError())
            $0.wake()
        }
    }

    private func drop(_ id: UInt32, _ error: any Error) {
        guard let ask = asks[id] else { return }
        close(id, ask, error)
        try? say(.cancel(id))
    }

    private func close(_ id: UInt32, _ ask: Ask, _ error: (any Error)?) {
        asks[id] = nil
        ask.finish(error)
        wake()
        rested()
    }

    /// 하던 것이 하나 끝났다. 남은 것이 없으면 떠나거나, 쉬어도 된다고 알린다.
    private func rested() {
        used = .now
        guard !busy else { return }
        if leaving { close() } else { tell.yield(.idle) }
    }

    private var busy: Bool { !asks.isEmpty || !pushed.isEmpty }

    /// 자리가 나거나 나갈 길이 트이기를 기다리던 것들을 깨운다. 저마다 다시 살펴보고 아니면 또 기다린다.
    private func wake() {
        let all = room
        room = []
        all.forEach { $0.resume() }
    }

    /// 마지막 요청이 끝나고 이만큼 쉬었나.
    func isIdle(for time: Duration) -> Bool { !busy && .now - used >= time }

    // MARK: 말하기

    private func speak(_ plain: Data) throws {
        guard end == nil else { throw Cut(reached: false) }
        let box = try tx.seal(plain)
        flying += box.count
        total += box.count
        spoke = .now
        wire.send(box) { [weak self] _ in self?.now { $0.sent(box.count) } }
    }

    private func say(_ words: Say) throws { try speak(Frame.say(words)) }

    private func sent(_ n: Int) {
        flying -= n
        if flying <= Self.crowd / 2, !room.isEmpty { wake() }
    }

    /// 알림 받을 자리를 알리거나(push) 거둔다(push_off). 컴퓨터가 적었다고 답할 때까지 기다린다.
    func post(_ words: Say) async throws {
        try say(words)
        plan()
        let once = Once<Void>()
        pushed.append(once)
        defer {
            pushed.removeAll { $0 === once }
            rested()
        }
        try await limit(pace.relay, or: Fault.slow) { try await once.value() }
    }

    /// 오래 조용했던 줄이면 살아 있는지 먼저 묻는다. 바꾸는 요청을 죽은 줄에 실어 보내면 닿았는지 알 수 없게 된다.
    func confirm() async {
        guard end == nil, .now - heard > pace.stale else { return }
        let once = Once<Void>()
        pongs.append(once)
        check()
        try? await once.value()
    }

    /// 앱이 다시 켜졌다. 자는 사이 죽은 줄이면 곧 알게 된다.
    func check() {
        ping()
        plan()
    }

    private func ping() {
        guard asked == nil else { return }
        (asked, marked) = (.now, total)
        try? say(.ping)
    }

    /// 느린 망으로 큰 것을 올리고 있으면 물음도 답도 그만큼 늦다. 초당 32KB 로 어림해 더 기다린다.
    private var slack: Duration { min(.seconds(30), .seconds(Double(total - landed) / 32_000)) }

    // MARK: 듣기

    private func listen() {
        guard !taking, end == nil, backlog?.isFull == false else { return }
        taking = true
        wire.take { [weak self] got in self?.now { $0.got(got) } }
    }

    private func got(_ got: Result<Data, End>) {
        taking = false
        guard end == nil else { return }
        do {
            let box = try got.get()
            heard = .now
            asked = nil
            answerPongs()
            try took(Frame.read(rx.open(box)))
        } catch {
            return finish(error as? End ?? .broken)
        }
        listen()
    }

    private func took(_ heard: Frame.Heard) {
        switch heard {
        case .piece(let id, let body):
            guard let ask = asks[id] else { return }
            ask.touch()
            ask.pipe?.push(body)
        case .told(let told): self.told(told)
        case .other: break
        }
    }

    private func told(_ told: Told) {
        if told.t == "bye" { return finish(told.why == "forgotten" ? .forgotten : .gone) }
        if told.t == "pong" { landed = marked }
        if told.t == "push_ok" {
            pushed.forEach { $0.settle(.success(())) }
            pushed = []
        }
        guard let id = told.id, let ask = asks[id] else { return }
        switch told.t {
        case "head":
            ask.got(told.status ?? 0, told.headers)
            if leaving, ask.endless { drop(id, Moved()) }
        case "end": close(id, ask, nil)
        case "err": close(id, ask, Refusal(told.msg ?? ""))
        default: break
        }
    }

    private func answerPongs() {
        pongs.forEach { $0.settle(.success(())) }
        pongs = []
    }

    // MARK: 시간

    private func network(_ viable: Bool) {
        lame = viable ? nil : .now
        if !viable { tell.yield(.shaky) }
        plan()
    }

    /// 다음에 살펴볼 때를 맞춘다. 가만히 있을 때는 20초에 한 번이면 된다.
    private func plan() {
        guard end == nil else { return }
        let now = ContinuousClock.now
        var due = spoke + pace.quiet
        if let asked { due = min(due, asked + pace.deaf + slack) }
        if let lame { due = min(due, lame + pace.shaky) }
        if !taking { due = min(due, now + pace.stuck) }
        if !room.isEmpty { due = min(due, now + .seconds(1)) }
        for ask in asks.values {
            if let limit = ask.limit { due = min(due, limit) }
            if asked == nil, ask.waiting { due = min(due, max(heard, ask.began) + pace.anxious) }
        }
        let wait = max(.milliseconds(10), due - now) / .seconds(1)
        timer.schedule(deadline: .now() + wait, leeway: .milliseconds(Int(wait * 50)))
    }

    private func tick() {
        guard end == nil else { return }
        let now = ContinuousClock.now
        if let lame, now - lame >= pace.shaky { return finish(.gone) }
        for (id, ask) in asks where ask.limit.map({ $0 <= now }) == true { drop(id, Fault.slow) }
        if !taking { unclog(now) }
        if let asked, now - asked >= pace.deaf + slack { return finish(.gone) }
        let anxious = asks.values.contains { $0.waiting && now - max(heard, $0.began) >= pace.anxious }
        if anxious || now - spoke >= pace.quiet { ping() }
        wake()
        plan()
    }

    /// 받아 가지 않는 답이 쌓여 듣기를 멈추었다. 다른 요청이 있으면 한참 손대지 않은 답을 끊어서 나머지를 살린다.
    private func unclog(_ now: ContinuousClock.Instant) {
        listen()
        if taking { return }
        if asks.count > 1 {
            for (id, ask) in asks where ask.pipe?.idle(now).map({ $0 >= pace.stuck }) == true { drop(id, Fault.slow) }
        }
        (heard, asked) = (now, nil)  // 듣지 않고 있으니 조용한 것이 당연하다
    }

    // MARK: 끝

    /// 더 나은 줄로 갈아탔다. 새 요청은 받지 않고, 하던 것이 끝나면 닫는다.
    func leave() {
        leaving = true
        for (id, ask) in asks where ask.endless { drop(id, Moved()) }
        if !busy { close() }
        wake()
    }

    /// 앱이 쉰다. 통째로 기다리는 답만 grace 안에서 마저 받고 닫는다. 닫힐 때까지 기다린다.
    func rest(within grace: Duration) async {
        leaving = true
        for (id, ask) in asks where !ask.whole { drop(id, Fault.away) }
        wake()
        if !busy { return close() }
        wire.queue.asyncAfter(deadline: .now() + grace / .seconds(1)) { [weak self] in
            self?.now { my in
                for id in my.asks.keys { my.drop(id, Fault.slow) }
                my.close()
            }
        }
        if end == nil { await withCheckedContinuation { over.append($0) } }
    }

    func close() {
        guard end == nil else { return }
        try? say(.bye)
        finish(.ours)
    }

    private func finish(_ why: End) {
        guard end == nil else { return }
        end = why
        timer.cancel()
        wire.close()
        let all = asks.values
        asks = [:]
        all.forEach { $0.finish(Cut(reached: $0.reached)) }
        wake()
        answerPongs()
        pushed.forEach { $0.settle(.failure(Cut(reached: true))) }
        pushed = []
        over.forEach { $0.resume() }
        over = []
        tell.yield(.ended(why))
        tell.finish()
    }
}
