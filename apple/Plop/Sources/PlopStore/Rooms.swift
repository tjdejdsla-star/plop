import Foundation
import PlopData

extension Projects {
    public func bounds(_ name: String) -> Shelf<Bounds> { nudges.shared(wire, API.bounds(name), on: []) }
    public func rules(_ name: String) -> Shelf<Rules> { nudges.shared(wire, API.rules(name), on: []) }
    public func scripts(_ name: String) -> Shelf<[Script]> { nudges.shared(wire, API.scripts(name), on: []) }
    public func kit(_ name: String) -> Shelf<Kit> { nudges.shared(wire, API.kit(name), on: []) }
    /// 지금 켜져 있는 서버들.
    public func ports() -> Shelf<[Served]> { nudges.shared(wire, API.ports, on: ["terms"]) }

    /// 묶을 만한 폴더. 빈 글이면 요즘 쓴 폴더.
    public func nooks(_ text: String, for project: String?) async -> [Nook] { (try? await wire.ask(API.nooks(text, for: project))) ?? [] }

    /// 폴더가 바뀌면 거기서 읽던 것도 모두 옛것이다.
    func turn(_ name: String) {
        (nudges.known(API.bounds(name).call) as Shelf<Bounds>?)?.touch()
        (nudges.known(API.rules(name).call) as Shelf<Rules>?)?.touch()
        (nudges.known(API.scripts(name).call) as Shelf<[Script]>?)?.touch()
    }
}

extension Plop {
    /// 화면이 스스로 겪은 문제를 한 마디로 말한다.
    public func complain(_ text: String) { tell(text, .fault) }

    // MARK: 새 프로젝트

    /// 새 프로젝트에 무엇을 묶을까.
    public enum Ground: Sendable, Hashable {
        case none
        case folder(String)
        case gitHub(String)
    }

    /// 만들고 폴더까지 묶는다. 폴더가 안 되면 까닭을 말하고, 프로젝트는 남는다.
    public func start(project: String, about: String? = nil, on ground: Ground = .none) async -> Bool {
        guard await add(project: project, about: about).value else { return false }
        switch ground {
        case .none: break
        case .folder(let path): _ = await bind(path, to: project).value
        case .gitHub(let address): await clone(address, into: project)
        }
        return true
    }

    // MARK: 작업 폴더

    @discardableResult
    public func bind(_ folder: String, to project: String) -> Task<Bool, Never> {
        let sent = act(API.bind(folder, to: project), projects.bounds(project).cover { _ in })
        Task { if await sent.value { projects.turn(project) } }
        return sent
    }

    public func unbind(_ folder: Bounds.Item, from project: String) {
        later(
            say("\(folder.name) 폴더를 뗐어요"), API.unbind(folder.path, from: project),
            projects.bounds(project).cover { $0.items.removeAll { $0.path == folder.path } },
            { [weak self] keeps in if keeps { self?.projects.turn(project) } })
    }

    /// GitHub 에서 받아 와 묶는다. 끝날 때까지 몇 분 걸릴 수 있다.
    @discardableResult
    public func clone(_ address: String, into project: String) async -> Bool {
        let done = await act(API.clone(address, into: project)).value
        if done { projects.turn(project) }
        return done
    }

    // MARK: 규칙과 도구

    public func set(rule: API.RuleChange, for project: String) {
        act(
            API.set(rule: rule, for: project),
            projects.rules(project).cover { rules in
                switch rule {
                case .setup(let lines): rules.setup = lines
                case .shared(let lines): rules.shared = lines
                case .prefix(let text): rules.prefix = text
                case .commit(let text): rules.commit = text
                case .asksPull(let on): rules.asksPull = on
                }
            })
    }

    public func set(tool: String, _ state: Kit.State, for project: String) {
        let shelf = projects.kit(project)
        guard var kit = shelf.value else { return }
        kit[tool: tool] = state
        act(API.set(kit: kit, for: project), shelf.cover { $0[tool: tool] = state })
    }

    /// 밖과 잇는 것 하나를 이 프로젝트에 늘 붙이거나 뺀다. 하나라도 고르면 나머지는 저절로 붙지 않는다.
    public func set(link: String, on: Bool, for project: String) {
        let shelf = projects.kit(project)
        guard var kit = shelf.value, let i = kit.links.firstIndex(where: { $0.id == link }) else { return }
        kit.links[i].state = on ? .on : .auto
        let chosen = kit.links.filter { $0.state == .on }.map(\.id)
        act(API.set(links: chosen.isEmpty ? nil : chosen, for: project), shelf.cover { $0.links = kit.links })
    }

    // MARK: 켜 보기

    /// 폴더에 적혀 있는 것을 켠다. 답은 그 터미널의 이름.
    public func run(_ script: String, in project: String) async -> String? {
        let terminal = await get(API.run(script, in: project))
        projects.ports().refresh()
        files.terminals.refresh()
        return terminal
    }

    public func stop(_ port: Served) {
        act(API.stop(port), projects.ports().cover { rows in rows.removeAll { $0.id == port.id } }, files.terminals.cover { _ in })
    }

    // MARK: 기억

    /// 기억 한 장을 고친다. 다른 데서 먼저 고쳤으면 `Fault.refused(409)`.
    public func write(sheet: Sheet, _ text: String, over: Bool = false) async throws(Fault) {
        let new = try await wire.ask(API.write(sheet: sheet.id, text, version: over ? nil : sheet.version))
        settings.sheet(sheet.id).put(new)
        settings.sheets.touch()
    }

    // MARK: 스레드 줄의 메뉴

    /// 봤지만 다시 볼 것으로.
    public func unsee(thread: Int) {
        act(
            API.all(.unseen, threads: [thread]),
            threads.bench.cover { rows in
                if let i = rows.firstIndex(where: { $0.id == thread }), rows[i].phase == .done { rows[i].phase = .fresh }
            },
            work.inbox.cover { _ in })
    }

    /// 끝난 소식을 조용히 받거나 다시 알린다. 내 차례는 언제나 알린다.
    public func hush(thread: Int, _ on: Bool) {
        act(
            API.mute(thread: thread, on),
            guess { world in
                world.notice?.mutedThreads.removeAll { $0 == thread }
                if on { world.notice?.mutedThreads.append(thread) }
            })
    }

    public func hush(project: String, _ on: Bool) {
        act(
            API.mute(project: project, on),
            guess { world in
                world.notice?.mutedProjects.removeAll { $0 == project }
                if on { world.notice?.mutedProjects.append(project) }
            })
    }

    /// 다른 앱에서 하던 대화를 스레드로 가져온다. 답은 그 스레드의 번호.
    public func bring(_ chat: Outside) async -> Int? {
        guard let thread = await get(API.bring(chat)) else { return nil }
        threads.bench.touch()
        tell(say("하던 대화를 가져왔어요"))
        return thread
    }
}
