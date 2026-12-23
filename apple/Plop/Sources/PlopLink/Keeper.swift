import Foundation
import PlopData

/// 컴퓨터 하나와 이어진 것을 지킨다. 언제 잇고, 언제 더 나은 길로 갈아타고, 언제 쉬는지를 여기서만 정한다.
actor Keeper {
    private struct Waiter {
        let since = ContinuousClock.now
        let go: CheckedContinuation<Line, any Error>
    }

    private(set) var computer: Computer
    private(set) var state = LinkState.resting
    let vault: any Vault
    private let dialer: Dialer
    private let senses: Senses
    private let pace: Pace

    private var watchers: [UUID: AsyncStream<LinkState>.Continuation] = [:]
    private var waiting: [UUID: Waiter] = [:]

    /// 앱이 켜져 있나. 쉬는 동안에는 요청이 올 때만 잇고 끝나면 거둔다
    private var awake = false
    private var ground: Ground?
    private var line: Line?
    /// 갈아탄 뒤 하던 일을 마치고 있는 줄
    private var leaving: [Line] = []
    /// 지금 줄이 곧 끊길 것 같거나 더 나은 망이 있다. 비슷한 길이라도 새 줄로 바꾼다
    private var loose = false

    private var dialing: Task<Void, Never>?
    private var turn = 0
    private var nap: Task<Void, Never>?
    private var climbing: Task<Void, Never>?
    private var finding: Task<Void, Never>?
    private var sensing: Task<Void, Never>?
    /// 거듭 안 된 수
    private var tries = 0
    private var failed: (why: Trouble, at: ContinuousClock.Instant)?
    /// 알림 자리를 바꾸는 일은 한 번에 하나씩 한다
    var posting: Task<Void, any Error>?

    init(_ computer: Computer, dialer: Dialer, vault: any Vault, senses: Senses) {
        (self.computer, self.dialer, self.vault, self.senses, pace) = (computer, dialer, vault, senses, dialer.pace)
    }

    isolated deinit {
        for task in [dialing, nap, climbing, finding, sensing] { task?.cancel() }
        watchers.values.forEach { $0.finish() }
        let lines = leaving + [line].compactMap { $0 }
        Task { for line in lines { await line.close() } }
    }

    // MARK: 화면이 보는 것

    private func show(_ new: LinkState) {
        guard new != state else { return }
        state = new
        for (id, out) in watchers { if case .terminated = out.yield(new) { watchers[id] = nil } }
    }

    /// 지금 모습을 먼저 주고, 바뀔 때마다 준다.
    nonisolated func states() -> AsyncStream<LinkState> {
        let (stream, out) = AsyncStream<LinkState>.makeStream(bufferingPolicy: .bufferingNewest(1))
        Task { await watch(out) }
        return stream
    }

    private func watch(_ out: AsyncStream<LinkState>.Continuation) {
        watchers[UUID()] = out
        out.yield(state)
    }

    // MARK: 켜고 끄기

    /// 앱이 켜졌다. 곧바로 잇고, 끊기면 다시 잇는다.
    func wake() {
        (tries, failed) = (0, nil)
        if let line { Task { await line.check() } } else { show(.connecting) }
        guard !awake else { return dial() }
        awake = true
        if let line { mind(line) }
        sensing = Task { [weak self, senses] in
            for await ground in senses.grounds() { await self?.moved(ground) }
        }
        climb()
    }

    /// 앱이 쉰다. 하던 요청만 마저 끝내고 모두 거둔다.
    func sleep() async {
        awake = false
        for task in [dialing, nap, climbing, finding, sensing] { task?.cancel() }
        (dialing, nap, climbing, finding, sensing, ground) = (nil, nil, nil, nil, nil, nil)
        turn += 1
        let lines = leaving + [line].compactMap { $0 }
        (line, leaving, loose) = (nil, [], false)
        release { _ in .failure(Fault.away) }
        show(.resting)
        await withTaskGroup(of: Void.self) { group in
            for line in lines { group.addTask { [pace] in await line.rest(within: pace.grace) } }
        }
    }

    /// 사람이 다시 해 보라고 했다.
    func retry() {
        (tries, failed) = (0, nil)
        guard line == nil else { return climb() }
        show(.connecting)
        dial(fresh: true)
    }

    // MARK: 요청이 탈 줄

    /// 살아 있는 줄. 없으면 이어질 때까지 기다린다. dead 는 방금 끊긴 것으로 드러난 줄이다.
    func line(after dead: Line? = nil) async throws -> Line {
        if let dead { lost(dead, .gone) }
        if let line { return line }
        if let failed, failed.why.final { throw failed.why.fault }
        if dialing == nil {
            // 방금 안 됐거나 잇는 족족 끊기면, 요청이 몰려와도 쉬는 때를 지킨다
            let rushed = failed.map { .now - $0.at < pace.breath } ?? (tries > 1)
            if rushed, let failed, nap == nil || hopeless(failed.why) { throw failed.why.fault }
            if !rushed || nap == nil { dial() }
        }
        let id = UUID()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation {
                if Task.isCancelled { $0.resume(throwing: CancellationError()) } else { waiting[id] = Waiter(go: $0) }
            }
        } onCancel: {
            Task { await self.giveUp(id) }
        }
    }

    private func giveUp(_ id: UUID) {
        waiting.removeValue(forKey: id)?.go.resume(throwing: CancellationError())
    }

    /// 기다리던 요청에 줄이나 까닭을 준다. nil 이면 더 기다린다.
    private func release(_ answer: (Waiter) -> Result<Line, any Error>?) {
        for (id, waiter) in waiting {
            guard let got = answer(waiter) else { continue }
            waiting[id] = nil
            waiter.go.resume(with: got)
        }
    }

    /// 조금 더 기다려도 달라지지 않을 까닭인가.
    private func hopeless(_ why: Trouble) -> Bool { why.final || why == .computerOff || !awake }

    // MARK: 잇기

    /// 줄을 놓는다. fresh 면 하던 것을 그만두고 새로 한다(망이 바뀌어 하던 것은 가망이 없다).
    private func dial(fresh: Bool = false) {
        if fresh { dialing?.cancel() } else if dialing != nil || line != nil { return }
        nap?.cancel()
        nap = nil
        turn += 1
        if line == nil, failed == nil { show(.connecting) }
        dialing = Task { [turn, dialer, computer, ground = ground ?? Ground()] in
            let got = ground.online ? await dialer.race(computer, word: nil, on: ground) : .failure(.phoneOffline)
            dialed(got, turn)
        }
    }

    private func dialed(_ got: Result<Line, Trouble>, _ turn: Int) {
        guard turn == self.turn else {
            if case .success(let line) = got { discard(line) }
            return
        }
        dialing = nil
        switch got {
        case .success(let line): arrive(line)
        case .failure(let why): if line == nil { fail(why) }
        }
    }

    /// 새 줄이 생겼다. 더 나은 길이면 갈아탄다.
    func arrive(_ new: Line) {
        if let old = line {
            guard loose || new.way.direct && !old.way.direct else { return discard(new) }
            leaving.append(old)
            Task { await old.leave() }
        }
        nap?.cancel()
        (line, nap, loose, failed) = (new, nil, false, nil)
        hear(new)
        if computer.learn(new.hello) { _ = try? vault.change(computer.id) { _ = $0.learn(new.hello) } }
        show(.connected(new.way))
        release { _ in .success(new) }
        climb()
        if awake { mind(new) } else { rest(new) }
    }

    /// 컴퓨터가 알림 자리를 잃었으면 다시 알려 준다.
    private func mind(_ line: Line) {
        if computer.mail != nil, !line.hello.push { Task { try? await pushAgain() } }
    }

    private func discard(_ line: Line) { Task { await line.close() } }

    private func fail(_ why: Trouble) {
        failed = (why, .now)
        show(.apart(why))
        release { hopeless(why) || .now - $0.since >= pace.hope ? .failure(why.fault) : nil }
        if awake, !why.final { again() }
    }

    /// 다음에 다시 이을 때를 잡는다. 거듭 안 되면 점점 드물게.
    private func again() {
        let rest = pace.rests[min(tries, pace.rests.count - 1)] * Double.random(in: 0.8...1.2)
        tries += 1
        nap = Task { [weak self] in
            try? await Task.sleep(for: rest)
            if !Task.isCancelled { await self?.rested() }
        }
    }

    private func rested() { if awake, nap != nil { dial() } }

    // MARK: 줄이 하는 말

    private func hear(_ line: Line) {
        Task { [weak self, weak line, news = line.news] in
            for await new in news {
                guard let self, let line else { return }
                await heard(new, line)
            }
        }
    }

    private func heard(_ news: Line.News, _ line: Line) {
        switch news {
        case .ended(let why):
            leaving.removeAll { $0 === line }
            lost(line, why)
        case _ where line !== self.line: break
        case .idle: if !awake { rest(line) }
        case .shaky, .better:
            loose = true
            dial(fresh: true)
        }
    }

    private func lost(_ line: Line, _ why: End) {
        guard line === self.line else { return }
        (self.line, loose) = (nil, false)
        climbing?.cancel()
        if .now - line.born >= pace.steady { tries = 0 }
        if why == .forgotten { return fail(.forgotten) }
        guard awake else { return show(.resting) }
        show(.connecting)
        if dialing == nil { again() }
        climb()
    }

    /// 쉬는 동안 잠깐 이은 줄은 쓰고 나면 거둔다.
    private func rest(_ line: Line) {
        Task { [weak self, pace] in
            try? await Task.sleep(for: pace.linger)
            await self?.shut(line)
        }
    }

    private func shut(_ line: Line) async {
        guard !awake, await line.isIdle(for: pace.linger), !awake, line === self.line else { return }
        self.line = nil
        show(.resting)
        await line.close()
    }

    // MARK: 같은 Wi-Fi 로 옮기기

    private func moved(_ new: Ground) {
        guard awake else { return }
        let was = ground
        ground = new
        guard let was else { return dial() }
        guard was != new else { return }
        tries = 0
        if line == nil { dial(fresh: true) } else { climb() }
    }

    /// 바로 이어져 있지 않은 동안 같은 Wi-Fi 에 컴퓨터가 있는지 찾고, 아는 주소도 몇 번 두드려 본다.
    private func climb() {
        climbing?.cancel()
        guard awake, line?.way.direct != true else {
            finding?.cancel()
            return finding = nil
        }
        if finding == nil {
            finding = Task { [weak self, spots = senses.spots(computer.room)] in
                for await spot in spots { await self?.found(spot) }
            }
        }
        guard line != nil else { return }
        climbing = Task { [weak self, pace] in
            for rest in pace.climbs {
                try? await Task.sleep(for: rest)
                guard !Task.isCancelled, await self?.step() == false else { return }
            }
        }
    }

    private func found(_ spot: Spot) {
        guard awake else { return }
        computer.spots.removeAll { $0 == spot }
        computer.spots.insert(spot, at: 0)
        Task { await step([spot]) }
    }

    /// 중계는 두고 가까운 주소만 두드려 본다.
    @discardableResult
    private func step(_ spots: [Spot]? = nil) async -> Bool {
        var target = computer
        target.spots = spots ?? target.spots
        guard case .success(let new) = await dialer.race(target, word: nil, on: ground ?? Ground(), relay: false) else { return false }
        if awake { arrive(new) } else { discard(new) }
        return true
    }

    // MARK: 적어 두기

    /// 알림 자리를 적는다. 열쇠고리에 먼저 적어야 컴퓨터에 알린 뒤 온 알림을 열 수 있다.
    func keep(_ mail: Mail?) throws {
        try vault.change(computer.id) { $0.mail = mail }
        computer.mail = mail
    }
}
