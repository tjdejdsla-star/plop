import Foundation
import PlopData

extension Plop {
    // MARK: 자동화

    /// 새로 만든다. 만들었으면 어떻게 알아들었는지가 든 것을 돌려준다.
    public func add(booking: API.BookingForm) async -> Booking? { await get(API.add(booking: booking)) }
    public func edit(booking: Int, _ form: API.BookingForm) async -> Booking? { await get(API.edit(booking: booking, form)) }

    public func press(booking: Int, _ act: API.BookingAct) {
        let call = API.booking(booking, act)
        guard act == .cancel else {
            self.act(call) { world in
                guard act != .run, let i = world.bookings.firstIndex(where: { $0.id == booking }) else { return }
                world.bookings[i].isOn = act == .resume
            }
            return
        }
        later(
            say("자동화를 지웠어요"), hide: { [guess { $0.bookings.removeAll { $0.id == booking } }] },
            show: { [weak self] in self?.unguess($0[0], keeps: $1) }, send: call)
    }

    public func set(addon: String, on: Bool) {
        act(API.set(addon: addon, on: on), on: auto.addons) { rows in
            if let i = rows.firstIndex(where: { $0.id == addon }) { rows[i].isOn = on }
        }
    }

    public func press(addon: String, _ act: API.AddonAct) {
        let (addons, call) = (auto.addons, API.addon(addon, act))
        guard act == .delete else {
            self.act(call, on: addons) { rows in
                if act == .run, let i = rows.firstIndex(where: { $0.id == addon }) { rows[i].isBusy = true }
            }
            return
        }
        later(
            say("기능을 지웠어요"), hide: { [addons.cover { rows in rows.removeAll { $0.id == addon } }] },
            show: { addons.uncover($0[0], keeps: $1) }, send: call)
    }

    public func edit(addon: String, _ text: String) { act(API.edit(addon: addon, text), on: auto.addons) { _ in } }
    /// 말로 적은 기능의 계획을 짠다.
    public func plan(addon text: String) async -> AddonPlan? { await get(API.plan(addon: text)) }
    public func revise(plan: String, _ text: String) async -> AddonPlan? { await get(API.revise(plan: plan, text)) }
    public func press(_ act: Need.Act) { if case .call(let call) = act.move { self.act(call) } }

    public func set(signal: String, on: Bool? = nil, move: Signal.Move? = nil) {
        act(API.set(signal: signal, on: on, move: move), on: auto.signals) { rows in
            guard let i = rows.firstIndex(where: { $0.id == signal }) else { return }
            if let on { rows[i].isOn = on }
            if let move { rows[i].move = move }
        }
    }

    // MARK: 허용과 권한

    public func set(level: Level?, for reach: API.Reach) {
        act(API.set(level: level, for: reach), on: settings.permission) { p in
            switch reach {
            case .everywhere: if let level { p.level = level }
            case .project(let name): p.projects[name] = level
            case .thread(let id): p.threads[id] = level
            case .engine(let id): p.engines[id] = level
            case .job: break
            }
        }
    }

    public func set(mode: Permission.Mode, for kind: String) {
        act(API.set(mode: mode, for: kind), on: settings.permission) { p in
            if let i = p.kinds.firstIndex(where: { $0.id == kind }) { p.kinds[i].mode = mode }
            for g in p.groups.indices {
                if let i = p.groups[g].kinds.firstIndex(where: { $0.id == kind }) { p.groups[g].kinds[i].mode = mode }
            }
        }
    }

    public func wait(minutes: Int) { act(API.wait(minutes: minutes), on: settings.permission) { $0.wait = minutes } }

    public func forget(grant: String) {
        act(API.forget(grant: grant), on: settings.grants) { rows in rows.removeAll { $0.id == grant } }
    }

    public func forgetAllGrants() { act(API.forgetAllGrants, on: settings.grants) { $0 = [] } }

    // MARK: AI 와 사용량

    public func set(role: Engines.Role, _ order: [Engines.Seat]) {
        act(API.set(role: role, order), on: settings.engines) { $0.roles[role] = order }
    }

    public func set(choosing: Engines.Choosing? = nil, saving: Engines.Saving? = nil) {
        act(API.set(choosing: choosing, saving: saving), on: settings.engines) { engines in
            if let choosing { engines.choosing = choosing }
            if let saving { engines.saving = saving }
        }
    }

    public func connect(engine: String, _ act: API.EngineAct) {
        self.act(API.connect(engine: engine, act), on: settings.engines) { engines in
            if let i = engines.all.firstIndex(where: { $0.id == engine }) { engines.all[i].isBusy = true }
        }
    }

    public func findEngines() { act(API.findEngines, on: settings.engines) { _ in } }
    public func refreshUsage(engine: String? = nil) { act(API.refreshUsage(engine: engine)) }
    public func readUsage(_ on: Bool) { act(API.readUsage(on)) { $0.usage?.isOff = !on } }

    // MARK: 폰과 알림

    public func set(notice change: API.NoticeChange) {
        act(API.set(notice: change)) { world in
            switch change {
            case .quiet(let span): world.notice?.quiet = span
            case .done(let when): world.notice?.done = when
            case .problem(let when): world.notice?.problem = when
            case .news(let when): world.notice?.news = when
            case .view(let view): world.notice?.view = view
            case .sound(let sound): world.notice?.sound = sound
            case .hides(let on): world.notice?.hides = on
            }
        }
    }

    public func mute(project: String, _ on: Bool) {
        act(API.mute(project: project, on)) { world in
            world.notice?.mutedProjects.removeAll { $0 == project }
            if on { world.notice?.mutedProjects.append(project) }
        }
    }

    public func mute(thread: Int, _ on: Bool) {
        act(API.mute(thread: thread, on)) { world in
            world.notice?.mutedThreads.removeAll { $0 == thread }
            if on { world.notice?.mutedThreads.append(thread) }
        }
    }

    public func noticesSeen() { act(API.noticesSeen) }
    public func testPush() { act(API.testPush) }

    /// 폰이 찍을 그림의 글을 받는다.
    public func pair() async -> Pairing? { await get(API.pair) }
    public func stopPairing() { act(API.stopPairing) }
    public func forget(phone: String) {
        act(API.forget(phone: phone), on: settings.phones) { p in p.phones.removeAll { $0.id == phone } }
    }
    public func relay(_ on: Bool) { act(API.relay(on), on: settings.phones) { $0.relay = on ? .on : .off } }

    // MARK: 처음, 새 판, 나머지

    public func finishFirstRun(level: Level, allowsNotice: Bool?) { act(API.finishFirstRun(level: level, allowsNotice: allowsNotice)) }
    public func closeFirstRun() { act(API.closeFirstRun) { $0.firstRun?.tasks = [] } }
    public func update(_ act: API.UpdateAct) { self.act(API.update(act), on: settings.update) { $0.isBusy = true } }
    public func set(depth: Depth) { act(API.set(depth: depth)) { $0.depth = depth } }
    public func fix(problem: String) { act(API.fix(problem: problem)) { $0.problems.removeAll { $0.id == problem } } }

    /// 기억 한 장을 고친다. 다른 데서 먼저 고쳤으면 까닭을 말하고 nil.
    public func write(sheet: Sheet, _ text: String) async -> Sheet? { await get(API.write(sheet: sheet.id, text, version: sheet.version)) }
    /// 이 일이 무엇인지 쉬운 말로.
    public func explain(job: Int) async -> String? { await get(API.explain(job: job)) }

    public func press(held: Int, _ act: API.HeldAct) {
        self.act(API.held(held, act)) { if act == .drop { $0.held.removeAll { $0.id == held } } }
    }
    public func newTalk() { act(API.newTalk) }

    private func get<T: Sendable>(_ query: Query<T>) async -> T? {
        do throws(Fault) { return try await wire.ask(query) } catch {
            tell(error.line, .fault)
            return nil
        }
    }
}
