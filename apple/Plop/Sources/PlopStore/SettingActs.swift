import Foundation
import PlopData

extension Plop {
    // MARK: 자동화

    /// 새로 만든다. 만들었으면 어떻게 알아들었는지가 든 것을 돌려준다.
    public func add(booking: API.BookingForm) async -> Booking? { await get(API.add(booking: booking)) }
    public func edit(booking: Int, _ form: API.BookingForm) async -> Booking? { await get(API.edit(booking: booking, form)) }

    public func press(booking: Int, _ act: API.BookingAct) {
        let call = API.booking(booking, act)
        switch act {
        case .cancel: later(Self.onMac(say("지웠어요")) ?? say("예약을 지웠어요"), call, guess { $0.bookings.removeAll { $0.id == booking } })
        // 본체의 말에는 "8번 예약"처럼 화면에 없는 번호가 들어 있다
        case .run: self.act(call, isSeen: true) { if $0 != nil { self.tell(Self.onMac(say("지금 할게요")) ?? say("지금 시작하라고 전했어요")) } }
        case .pause, .resume:
            let cover = guess { world in
                if let i = world.bookings.firstIndex(where: { $0.id == booking }) { world.bookings[i].isOn = act == .resume }
            }
            self.act(call, isSeen: true) { cover($0 != nil) }
        }
    }

    private func change(addon: String, _ call: Call, done: String? = nil, _ edit: @escaping (inout Addon) -> Void) {
        act(
            call, done: done,
            auto.addons.cover { rows in
                if let i = rows.firstIndex(where: { $0.id == addon }) { edit(&rows[i]) }
            })
    }

    public func set(addon: String, on: Bool) { change(addon: addon, API.set(addon: addon, on: on)) { $0.isOn = on } }

    public func press(addon: String, _ act: API.AddonAct) {
        let call = API.addon(addon, act)
        // Mac 은 짧게, 폰은 끝날 때 알린다고까지 말한다
        let said = act == .run ? Self.onMac(say("지금 할게요")) ?? say("지금 하고 있어요. 끝나면 알릴게요") : nil
        guard act == .delete else { return change(addon: addon, call, done: said) { if act == .run { $0.isBusy = true } } }
        later(say("기능을 지웠어요"), call, auto.addons.cover { rows in rows.removeAll { $0.id == addon } })
    }

    public func edit(addon: String, _ text: String) { change(addon: addon, API.edit(addon: addon, text)) { _ in } }
    /// 말로 적은 기능의 계획을 짠다.
    public func plan(addon text: String) async -> AddonPlan? { await get(API.plan(addon: text)) }
    public func revise(plan: String, _ text: String) async -> AddonPlan? { await get(API.revise(plan: plan, text)) }
    public func press(_ act: Need.Act) { if case .call(let call) = act.move { self.act(call) } }

    public func set(signal: String, on: Bool? = nil, move: Signal.Move? = nil) {
        act(
            API.set(signal: signal, on: on, move: move),
            auto.signals.cover { page in
                guard let i = page.sources.firstIndex(where: { $0.id == signal }) else { return }
                if let on { page.sources[i].isOn = on }
                if let move { page.sources[i].move = move }
            })
    }

    /// 멈추면 알려 주게 한다.
    public func watch(url: String, name: String? = nil) { act(API.watch(url: url, name: name), auto.signals.cover { _ in }) }
    public func watch(_ program: Program) {
        let cover = auto.signals.cover { page in page.found.removeAll { $0.id == program.id } }
        act(API.watch(program), saying: Self.onMac(say("지켜볼게요")) ?? say("\(program.name) 서버를 지켜볼게요"), isSeen: true) { cover($0 != nil) }
    }
    public func stopOffering() { act(API.stopOffering, auto.signals.cover { $0.isOffering = false }) }
    public func unwatch(_ id: String) {
        later(say("뺐어요"), API.unwatch(id), auto.signals.cover { page in page.watched.removeAll { $0.id == id } })
    }
    /// 멈췄을 때 맡길지 물을까, 알리기만 할까.
    public func set(watched id: String, asks: Bool) {
        act(
            API.set(watched: id, asks: asks),
            auto.signals.cover { page in
                if let i = page.watched.firstIndex(where: { $0.id == id }) { page.watched[i].move = asks ? .ask : .tell }
            })
    }

    // MARK: 허용과 권한

    public func set(level: Level?, for reach: API.Reach) {
        act(
            API.set(level: level, for: reach),
            settings.permission.cover { p in
                switch reach {
                case .everywhere: if let level { p.level = level }
                case .project(let name): p.projects[name] = level
                case .thread(let id): p.threads[id] = level
                case .engine(let id): p.engines[id] = level
                case .job: break
                }
            })
    }

    public func set(mode: Permission.Mode, for kind: String) {
        act(
            API.set(mode: mode, for: kind),
            settings.permission.cover { p in
                if let i = p.kinds.firstIndex(where: { $0.id == kind }) { p.kinds[i].mode = mode }
                for g in p.groups.indices {
                    if let i = p.groups[g].kinds.firstIndex(where: { $0.id == kind }) { p.groups[g].kinds[i].mode = mode }
                }
            })
    }

    public func wait(minutes: Int) { act(API.wait(minutes: minutes), settings.permission.cover { $0.wait = minutes }) }
    public func forget(grant: String) {
        later(say("허용을 거뒀어요"), API.forget(grant: grant), settings.grants.cover { rows in rows.removeAll { $0.id == grant } })
    }
    /// 막힌 것을 이번만 지나가게 한다.
    public func pass(_ passed: Passed) {
        act(
            API.pass(passed.id),
            settings.log(days: Settings.logDays).cover { rows in
                if let i = rows.firstIndex(where: { $0.id == passed.id }) { rows[i].canPass = false }
            })
    }
    public func forgetAllGrants() { later(say("기억한 허용을 모두 거뒀어요"), API.forgetAllGrants, settings.grants.cover { $0 = [] }) }

    // MARK: AI 와 사용량

    public func set(role: Engines.Role, _ order: [Engines.Seat]) {
        act(API.set(role: role, order), settings.engines.cover { $0.roles[role] = order })
    }

    public func set(choosing: Engines.Choosing? = nil, saving: Engines.Saving? = nil) {
        act(
            API.set(choosing: choosing, saving: saving),
            settings.engines.cover { engines in
                if let choosing { engines.choosing = choosing }
                if let saving { engines.saving = saving }
            })
    }

    public func connect(engine: String, _ act: API.EngineAct) {
        self.act(
            API.connect(engine: engine, act),
            settings.engines.cover { engines in
                if let i = engines.all.firstIndex(where: { $0.id == engine }) { engines.all[i].isBusy = true }
            })
    }

    @discardableResult
    public func findEngines() -> Task<Bool, Never> { act(API.findEngines, settings.engines.cover { _ in }) }
    /// 한도에 닿아 쉬던 AI 도 풀고 사용량을 새로 받는다.
    public func refreshUsage() async {
        guard let now = await get(API.refreshUsage) else { return }
        if now.hasWoken {
            tell(now.isComing ? say("쉬던 AI 를 풀고 새로 받는 중이에요") : say("쉬던 AI 를 풀고 새로 받았어요"))
        } else {
            tell(now.isComing ? say("사용량을 새로 받는 중이에요") : say("방금 새로 받았어요"))
        }
    }
    public func redo(_ job: Int, again: Bool) {
        act(
            API.redo(job, again: again), done: again ? say("원래 AI 로 다시 하도록 차례에 넣었어요") : say("그대로 두었어요"),
            guess { $0.redo.removeAll { $0.id == job } })
    }
    public func readUsage(_ on: Bool) { act(API.readUsage(on), guess { $0.usage?.isOff = !on }) }

    // MARK: 폰과 알림

    public func set(notice change: API.NoticeChange) {
        act(
            API.set(notice: change),
            guess { world in
                switch change {
                case .quiet(let span): world.notice?.quiet = span
                case .done(let when): world.notice?.done = when
                case .problem(let when): world.notice?.problem = when
                case .news(let when): world.notice?.news = when
                case .view(let view): world.notice?.view = view
                case .sound(let sound): world.notice?.sound = sound
                case .hides(let on): world.notice?.hides = on
                case .folds(let on): world.notice?.folds = on
                case .tellsOutside(let on): world.notice?.tellsOutside = on
                }
            })
    }

    public func mute(project: String, _ on: Bool) {
        act(
            API.mute(project: project, on),
            guess { world in
                world.notice?.mutedProjects.removeAll { $0 == project }
                if on { world.notice?.mutedProjects.append(project) }
            })
    }

    public func mute(thread: Int, _ on: Bool) {
        act(
            API.mute(thread: thread, on),
            guess { world in
                world.notice?.mutedThreads.removeAll { $0 == thread }
                if on { world.notice?.mutedThreads.append(thread) }
            })
    }

    public func noticesSeen() { act(API.noticesSeen) }
    /// 이 기기가 받을 알림. 답이 없으면 nil.
    public func take(of device: String) async -> Notice.Take? { try? await wire.ask(API.take(of: device)) }
    public func set(take: Notice.Take, of device: String) async -> Notice.Take? {
        guard let now = try? await wire.ask(API.set(take: take, of: device)) else {
            tell(say("수신 범위를 저장하지 못했어요"), .fault)
            return nil
        }
        return now
    }
    /// 시험 알림을 보낸다. 답은 어떻게 됐는지 한 줄.
    public func testPush() async -> String {
        guard let count = try? await wire.ask(API.testPush) else { return say("시험 알림 발송을 확인하지 못했어요.") }
        return count > 0 ? say("시험 알림 \(count)건을 발송했어요.") : say("알림을 보내지 못했어요. 기기 연결과 알림 권한을 확인하세요.")
    }

    /// 폰이 찍을 그림의 글을 받는다.
    public func pair() async -> Pairing? { await get(API.pair) }
    public func stopPairing() { act(API.stopPairing, settings.phones.cover { $0.pairing = nil }) }
    /// 끊은 폰이 저절로 다시 이어지지 않게, 본체가 내 기기를 저절로 잇는 것도 끈다.
    public func forget(phone: String) {
        let cover = settings.phones.cover { p in
            p.phones.removeAll { $0.id == phone }
            if p.takesFamily != nil { p.takesFamily = false }
        }
        act(API.forget(phone: phone), saying: say("연결을 끊었어요")) { cover($0 != nil) }
    }
    public func family(_ on: Bool) { act(API.family(on), settings.phones.cover { $0.takesFamily = on }) }
    public func relay(_ on: Bool) { act(API.relay(on), settings.phones.cover { $0.relay = on ? .on : .off }) }

    // MARK: 처음, 새 판, 나머지

    public func finishFirstRun(level: Level, allowsNotice: Bool?) { act(API.finishFirstRun(level: level, allowsNotice: allowsNotice)) }
    public func closeFirstRun() { act(API.closeFirstRun, guess { $0.firstRun?.tasks = [] }) }
    public func update(_ act: API.UpdateAct) { self.act(API.update(act), settings.update.cover { $0.isBusy = true }) }
    public func set(autoUpdate on: Bool) { act(API.set(autoUpdate: on), settings.update.cover { $0.isAuto = on }) }
    public func set(betaUpdate on: Bool) { act(API.set(betaUpdate: on), settings.update.cover { $0.isBeta = on }) }
    public func set(depth: Depth) { act(API.set(depth: depth), guess { $0.depth = depth }) }
    public func fix(problem: String) { act(API.fix(problem: problem), guess { $0.problems.removeAll { $0.id == problem } }) }

    /// 기억 한 장을 고친다. 다른 데서 먼저 고쳤으면 까닭을 말하고 nil.

    /// 이 일이 무엇인지 쉬운 말로.
    public func explain(job: Int) async -> String? { await get(API.explain(job: job)) }

    public func press(held: Int, _ act: API.HeldAct) {
        self.act(API.held(held, act), guess { if act == .drop { $0.held.removeAll { $0.id == held } } })
    }
    public func newTalk() { act(API.newTalk) }
}
