import Foundation
import PlopData

/// 설정의 뒤쪽이 보는 것: 붙인 도구, 키, 컴퓨터, 저장 공간. 볼 때만 가져온다.
///
///     SettingLoaded(plop.gear.keys) { box in … }
public final class Gear {
    public let tools: Shelf<ToolPage>
    public let picks: Shelf<[ToolPick]>
    public let connectors: Shelf<[Connector]>
    public let telegram: Shelf<Bot>
    public let slack: Shelf<Bot>
    /// 컴퓨터 앞에서만 읽힌다. 폰에서는 실패한다.
    public let google: Shelf<GoogleBook>
    public let netGate: Shelf<NetGate>
    public let keys: Shelf<Keybox>

    public let machine: Shelf<Machine>
    public let awake: Shelf<Awake>
    public let command: Shelf<TermCommand>
    public let workPlace: Shelf<WorkPlace>
    public let services: Shelf<[Service]>
    /// 폰에서 보는 기기 목록.
    public let devices: Shelf<Phones>
    public let peers: Shelf<[Peer]>

    public let storage: Shelf<Storage>
    public let sites: Shelf<SiteSpace>
    public let backups: Shelf<BackupShelf>
    public let checkup: Shelf<Checkup>

    init(_ wire: Wire, _ nudges: Nudges) {
        tools = nudges.shelf(wire, API.tools, on: ["inbox"])
        picks = nudges.shelf(wire, API.toolPicks, on: [])
        connectors = nudges.shelf(wire, API.connectors, on: [])
        telegram = nudges.shelf(wire, API.telegram, on: [])
        slack = nudges.shelf(wire, API.slackBot, on: [])
        google = nudges.shelf(wire, API.google, on: [])
        netGate = nudges.shelf(wire, API.netGate, on: [])
        keys = nudges.shelf(wire, API.keybox, on: ["done"])
        machine = nudges.shelf(wire, API.machine, on: [])
        awake = nudges.shelf(wire, API.awake, on: [])
        command = nudges.shelf(wire, API.command, on: [])
        workPlace = nudges.shelf(wire, API.workPlace, on: [])
        services = nudges.shelf(wire, API.services, on: [])
        devices = nudges.shelf(wire, API.devices, on: ["links"])
        peers = nudges.shelf(wire, API.peers, on: ["macs"])
        storage = nudges.shelf(wire, API.storage, on: [])
        sites = nudges.shelf(wire, API.sites, on: [])
        backups = nudges.shelf(wire, API.backups, on: [])
        checkup = nudges.shelf(wire, API.checkup, on: ["problems"])
    }
}

extension Plop {
    public var gear: Gear { settings.gear }

    /// 적는 칸이 있는 자리에서 쓴다. 안 되면 까닭을 돌려줘 칸 바로 아래에 보이게 한다.
    func attempt(_ call: Call) async -> String? {
        do throws(Fault) {
            try await wire.tell(call)
            return nil
        } catch {
            return error.line
        }
    }

    // MARK: 도구

    private func change(_ tool: Tool, _ edit: @escaping (inout Tool) -> Void) -> Cover {
        gear.tools.cover { page in if let i = page.tools.firstIndex(where: { $0.id == tool.id }) { edit(&page.tools[i]) } }
    }

    public func set(tool: Tool, on: Bool) { act(API.set(tool: tool.id, on: on), change(tool) { $0.isOn = on }) }
    public func delete(tool: Tool) {
        later(say("\(tool.name) 도구를 지웠어요"), API.delete(tool: tool.id), gear.tools.cover { page in page.tools.removeAll { $0.id == tool.id } })
    }
    /// plop 이 권하는 것을 받는다.
    public func fetch(tool: Tool) { act(API.fetch(tool: tool.id), saying: say("받고 있어요. 다 받으면 붙일지 물어볼게요")) { _ in } }
    public func renew(tool: Tool) async -> ToolDraft? { await get(API.renew(tool: tool.id)) }
    public func log(of tool: Tool) async -> [String] { await get(API.log(tool: tool.id)) ?? [] }

    /// 붙은 도구들이 도는지 다시 알아본다. 알아보는 동안의 목록을 먼저 보인다.
    public func lookTools() { Task { if let page = await get(API.freshTools) { gear.tools.put(page) } } }

    public func add(tool: API.ToolSource) async throws(Fault) -> ToolDraft { try await wire.ask(API.add(tool: tool)) }
    /// 받은 것을 다 살펴봤는지.
    public func draft(_ id: String) async -> ToolDraft? { try? await wire.ask(API.draft(id)) }
    public func settle(draft: ToolDraft, attach: Bool) async -> Bool {
        let isDone = await act(API.settle(draft: draft.id, attach: attach), gear.tools.cover { $0.waiting.removeAll { $0 == draft.id } }).value
        return isDone
    }

    public func pick(tool: String, _ use: ToolPick.Use) {
        act(API.pick(tool: tool, use), gear.picks.cover { all in if let i = all.firstIndex(where: { $0.name == tool }) { all[i].use = use } })
    }

    // MARK: 바깥 서비스

    public func lookConnectors() { act(API.lookConnectors, isSeen: true) { [gear] _ in gear.connectors.refresh() } }
    public func set(connector: Connector, on: Bool) {
        var paused = Set(gear.connectors.value?.filter { $0.state == .paused }.map(\.id) ?? [])
        if on { paused.remove(connector.id) } else { paused.insert(connector.id) }
        act(
            API.pause(connectors: paused.sorted()),
            gear.connectors.cover { all in if let i = all.firstIndex(where: { $0.id == connector.id }) { all[i].state = on ? .on : .paused } })
    }

    public func join(service: String) async -> Joining? { await get(API.join(service: service)) }
    public func leave(service: String) { act(API.leave(service: service), isSeen: true) { _ in } }

    /// 안 되면 까닭.
    public func telegram(key: String) async -> String? {
        let problem = await attempt(API.telegram(key: key))
        await gear.telegram.reload()
        return problem
    }
    public func slack(key: String, person: String, room: String) async -> String? {
        let problem = await attempt(API.slack(key: key, person: person, room: room))
        await gear.slack.reload()
        return problem
    }
    public func set(messenger: API.Messenger, on: Bool) {
        let shelf = messenger == .telegram ? gear.telegram : gear.slack
        act(API.set(messenger: messenger, on: on), shelf.cover { $0.isOn = on })
    }

    /// 안 되면 그 까닭.
    public func google(_ act: API.GoogleAct) async -> String? {
        let problem = await attempt(API.google(act))
        gear.google.refresh()
        await settings.accounts.reload()
        return problem
    }

    /// 로그인을 시작한다. 브라우저로 열 주소를 받는다.
    public func joinGoogle(label: String, services: [String]) async throws(Fault) -> GoogleDoor {
        try await wire.ask(API.joinGoogle(label: label, services: services))
    }

    /// 로그인이 끝났는지 본다. 답이 없으면 nil.
    public func googleNow() async -> GoogleBook? { try? await wire.ask(API.google) }

    public func set(netGate: String?) async -> String? {
        let problem = await attempt(API.set(netGate: netGate))
        if problem == nil { await gear.netGate.reload() }
        return problem
    }

    // MARK: 키

    /// 맡긴 값은 여기를 지나갈 뿐 어디에도 남기지 않는다. 안 되면 까닭.
    public func put(key: String, value: String, hosts: [String]) async -> String? {
        let problem = await attempt(API.put(key: key, value: value, hosts: hosts))
        if problem == nil {
            tell(say("‘\(key)’ 키를 맡겼어요"))
            await gear.keys.reload()
        }
        return problem
    }

    public func set(key: String, _ rule: API.KeyRule) {
        act(
            API.set(key: key, rule),
            gear.keys.cover { box in
                guard let i = box.keys.firstIndex(where: { $0.name == key }) else { return }
                switch rule {
                case .hosts(let hosts): box.keys[i].hosts = hosts
                case .ask(let ask): box.keys[i].ask = ask
                case .limit(let count): box.keys[i].limit = count
                }
            })
    }
    public func remove(key: String) { later(say("키를 지웠어요"), API.remove(key: key), gear.keys.cover { box in box.keys.removeAll { $0.name == key } }) }
    public func test(key: String) async -> String? {
        let line = await get(API.test(key: key))
        gear.keys.refresh()
        return line
    }

    // MARK: 지운 것

    /// 되돌릴 수 없다. 그 줄에서 한 번 더 물은 뒤에만 부른다.
    public func erase(_ row: Trash.Row) {
        act(API.erase(row), done: say("완전히 지웠어요"), threads.trash.cover { trash in trash.rows.removeAll { $0.id == row.id } })
    }
}

// MARK: - 컴퓨터

extension Plop {
    public func set(awake on: Bool) { act(API.set(awake: on), gear.awake.cover { $0.isOn = on }) }
    public func set(alwaysAwake on: Bool) { act(API.set(alwaysAwake: on), gear.awake.cover { $0.isAlways = on }) }
    public func set(command on: Bool) { act(API.set(command: on), gear.command.cover { $0.isOn = on }) }
    /// 바꿨으면 참. 다시 켜야 쓴다.
    public func set(workPlace path: String) async -> Bool { await act(API.set(workPlace: path), gear.workPlace.cover { _ in }).value }

    public func press(service: Service, _ deed: Service.Act) {
        act(API.press(service: service.id, deed.id), gear.services.cover { all in if let i = all.firstIndex(where: { $0.id == service.id }) { all[i].busy = deed.name } })
    }
    public func watch(service: Service, _ on: Bool) {
        act(API.watch(service: service.id, on), gear.services.cover { all in if let i = all.firstIndex(where: { $0.id == service.id }) { all[i].isWatched = on } })
    }
    public func watch(service: Service, asks: Bool) {
        act(API.watch(service: service.id, asks: asks), gear.services.cover { all in if let i = all.firstIndex(where: { $0.id == service.id }) { all[i].asksWhenDown = asks } })
    }

    public func resetFirstRun() { act(API.resetFirstRun, saying: say("처음 안내를 다시 보여 드릴게요")) { _ in } }

    public func forget(device: String) {
        act(API.forget(device: device), done: say("연결을 끊었어요"), gear.devices.cover { p in p.phones.removeAll { $0.id == device } })
    }

    /// 다른 컴퓨터의 QR 글을 붙여 넣어 잇는다. 안 되면 까닭.
    public func add(peer code: String) async -> String? {
        let problem = await attempt(API.add(peer: code))
        if problem == nil {
            tell(say("다른 Mac 을 붙였어요"))
            await gear.peers.reload()
        }
        return problem
    }
    public func forget(peer: String) {
        later(say("\(peer) 컴퓨터를 뗐어요"), API.forget(peer: peer), gear.peers.cover { all in all.removeAll { $0.name == peer } })
    }

    // MARK: 저장 공간

    public func clear(_ part: Storage.Part) {
        act(API.clear(storage: part.id), gear.storage.cover { all in if let i = all.parts.firstIndex(where: { $0.id == part.id }) { all.parts[i].bytes = 0 } })
    }
    public func cleanSites() async -> Bool { await act(API.cleanSites, gear.sites.cover { _ in }).value }

    public func makeBackup() { act(API.makeBackup, isSeen: true) { [gear] _ in gear.backups.refresh() } }
    /// 꺼내 두기까지. 바꾸는 것은 다시 켤 때다.
    public func restore(backup: Backup) async -> Bool { await act(API.restore(backup: backup.name), gear.backups.cover { $0.isWaiting = true }).value }
    public func cancelRestore() { act(API.cancelRestore, gear.backups.cover { $0.isWaiting = false }) }
    /// 다른 자리에 둘 백업 파일. 안 되면 까닭을 말하고 nil.
    public func file(of backup: Backup) async -> URL? {
        guard let body = API.body(of: backup) else { return nil }
        do { return try await media.file(body, named: backup.name) } catch {
            tell(Fault(error).line, .fault)
            return nil
        }
    }

    // MARK: 문제

    /// 기록 파일까지 살핀다. 끝날 때까지 기다린다.
    public func check() async {
        guard await act(API.check, isSeen: true, { _ in }).value else { return }
        await gear.checkup.reload()
    }
    public func report(without parts: Set<String>) async -> ReportDraft? { await get(API.report(without: parts)) }
}

extension Shelf {
    /// 가진 것을 옛것으로 친다. 보고 있으면 바로, 아니면 다음에 보일 때 새로 가져온다.
    public func expire() { touch() }
}
