import Foundation

// MARK: - 도구와 연결

extension API {
    public static let tools = Query<ToolPage>(get("/extend"))
    /// 붙은 도구들이 도는지 다시 알아본다.
    public static let freshTools = Query<ToolPage>(get("/extend", ["fresh": "1"]))
    public static func set(tool: String, on: Bool) -> Call { post("/extend/\(escape(tool))", ["on": .bool(on)]) }
    public static func delete(tool: String) -> Call { post("/extend/\(escape(tool))/delete") }
    /// plop 의 목록에 있는 것을 받는다. 다 받으면 붙일지 묻는 카드가 온다.
    public static func fetch(tool: String) -> Call { post("/extend/\(escape(tool))/get") }
    public static func renew(tool: String) -> Query<ToolDraft> { Query(post("/extend/\(escape(tool))/update", patience: 120), at: "staged") }
    public static func log(tool: String) -> Query<[String]> { Query(get("/extend/\(escape(tool))/log")) { $0["lines"].texts } }

    /// 주소, 이 컴퓨터의 자리, 또는 붙여 넣은 글에서.
    public enum ToolSource: Sendable, Equatable {
        case link(String), file(String), text(String)
    }
    public static func add(tool: ToolSource) -> Query<ToolDraft> {
        let body: JSON =
            switch tool {
            case .link(let url): ["url": .string(url)]
            case .file(let path): ["path": .string(path)]
            case .text(let text): ["text": .string(text)]
            }
        return Query(post("/extend/add", body, patience: 120), at: "staged")
    }
    public static func draft(_ id: String) -> Query<ToolDraft> { Query(get("/extend/add/\(escape(id))"), at: "staged") }
    public static func settle(draft: String, attach: Bool) -> Call {
        post("/extend/add/\(escape(draft))/\(attach ? "attach" : "drop")", patience: 120)
    }

    private static let claude = "engine:claude"
    public static let toolPicks = Query<[ToolPick]>.list(get("/extend/mcp/pick", ["scope": claude]), at: "items")
    public static func pick(tool: String, _ use: ToolPick.Use) -> Call {
        let use: JSON = switch use { case .auto: .null case .always: true case .never: false }
        return post("/extend/mcp/pick", ["scope": .string(claude), "name": .string(tool), "use": use])
    }

    public static let connectors = Query<[Connector]>.list(get("/connectors"), at: "items")
    public static let lookConnectors = post("/connectors", ["refresh": true])
    /// 이어 두었지만 쓰지 않을 것들.
    public static func pause(connectors: [String]) -> Call { post("/connectors", ["off": .array(connectors.map(JSON.string))]) }

    /// 노션, 지라처럼 AI 의 계정에 잇는 서비스.
    public static func join(service: String) -> Query<Joining> { Query(post("/extend/connect", ["service": .string(service)], patience: 40)) }
    public static func leave(service: String) -> Call { post("/extend/connect/\(escape(service))/drop") }

    public static let telegram = Query<Bot>(get("/channels/telegram/link"))
    public static func telegram(key: String) -> Call { post("/channels/telegram/link", ["token": .string(key)], patience: 40) }
    public static func slack(key: String, person: String, room: String) -> Call {
        post("/channels/slack/link", ["token": .string(key), "user": .string(person), "channel": .string(room)], patience: 40)
    }
    public static let slackBot = Query<Bot>(get("/channels/slack/link"))
    public enum Messenger: String, Sendable { case telegram, slack }
    public static func set(messenger: Messenger, on: Bool) -> Call { post("/channels/\(messenger.rawValue)", ["on": .bool(on)]) }

    public static let google = Query<GoogleBook>(get("/internal/direct/state"))
    public enum GoogleAct: Sendable {
        case register(JSON)
        case first(String), leave(String), rename(String, String)
        case cancel, forget
    }
    /// 이 컴퓨터 앞에서만 받는다.
    public static func google(_ act: GoogleAct) -> Call {
        let body: JSON =
            switch act {
            case .register(let file): ["action": "register", "desktop": file]
            case .first(let id): ["action": "default", "uid": .string(id)]
            case .leave(let id): ["action": "disconnect", "uid": .string(id)]
            case .rename(let id, let label): ["action": "rename", "uid": .string(id), "label": .string(label)]
            case .cancel: ["action": "cancel"]
            case .forget: ["action": "forget"]
            }
        return direct(body)
    }
    /// 로그인을 시작한다. 브라우저로 열 주소가 온다.
    public static func joinGoogle(label: String, services: [String]) -> Query<GoogleDoor> {
        Query(direct(["action": "connect", "services": .array(services.map(JSON.string)), "label": .string(label)]))
    }
    private static func direct(_ body: JSON) -> Call {
        var call = post("/internal/direct", body, patience: 40)
        call.headers["x-plop-settings"] = "direct"
        return call
    }

    public static let netGate = Query<NetGate>(get("/settings/proxy"))
    /// nil 이면 적어 둔 것을 지우고 macOS 의 설정을 따른다.
    public static func set(netGate: String?) -> Call { post("/settings/proxy", ["proxy": JSON(netGate)]) }
}

// MARK: - 키

extension API {
    public static let keybox = Query<Keybox>(get("/keybox"))
    public static func put(key: String, value: String, hosts: [String]) -> Call {
        post("/keybox", ["action": "put", "name": .string(key), "value": .string(value), "hosts": .array(hosts.map(JSON.string))])
    }
    public enum KeyRule: Sendable { case hosts([String]), ask(Keybox.Ask), limit(Int) }
    public static func set(key: String, _ rule: KeyRule) -> Call {
        let (name, value): (String, JSON) =
            switch rule {
            case .hosts(let hosts): ("hosts", .array(hosts.map(JSON.string)))
            case .ask(let ask): ("ask", .string(ask.rawValue))
            case .limit(let count): ("limit", .int(count))
            }
        return post("/keybox", ["action": "policy", "name": .string(key), name: value])
    }
    public static func remove(key: String) -> Call { post("/keybox", ["action": "remove", "name": .string(key)]) }
    public static func test(key: String) -> Query<String> {
        Query(post("/keybox", ["action": "test", "name": .string(key)], patience: 40)) { $0["test"]["say"].line }
    }
}

// MARK: - 컴퓨터

extension API {
    public static let machine = Query<Machine>(get("/health"))
    public static let awake = Query<Awake>(get("/awake"))
    public static func set(awake on: Bool) -> Call { post("/awake", ["on": .bool(on)]) }
    public static func set(alwaysAwake on: Bool) -> Call { post("/awake", ["always": .bool(on)]) }
    public static let command = Query<TermCommand>(get("/cli"))
    public static func set(command on: Bool) -> Call { post("/cli", ["on": .bool(on)]) }
    public static let workPlace = Query<WorkPlace>(get("/settings/workdir"))
    public static func set(workPlace path: String) -> Call { post("/settings/workdir", ["path": .string(path)]) }

    public static let services = Query<[Service]>.list(get("/controls"), at: "controls")
    public static func press(service: String, _ act: String) -> Call { post("/controls/\(escape(service))/\(escape(act))") }
    public static func watch(service: String, _ on: Bool) -> Call { post("/controls/\(escape(service))/watch", ["on": .bool(on)]) }
    /// 꺼졌을 때 알리기만 할지, 맡길지 물을지.
    public static func watch(service: String, asks: Bool) -> Call { post("/controls/\(escape(service))/watch", ["do": .string(asks ? "ask" : "notify")]) }

    /// 처음 안내를 다시 보인다.
    public static let resetFirstRun = post("/firstrun/reset")

    /// 폰에서도 볼 수 있는 기기 목록. 컴퓨터 앞에서는 길까지 함께 오는 `phones` 를 쓴다.
    public static let devices = Query<Phones>(get("/link/devices"))
    public static func forget(device: String) -> Call { post("/link/devices/\(escape(device))/forget") }

    public static let peers = Query<[Peer]>.list(get("/peers"), at: "peers")
    public static func add(peer code: String) -> Call { post("/peers", ["qr": .string(code)], patience: 40) }
    public static func forget(peer: String) -> Call { post("/peers/\(escape(peer))/forget") }
}

// MARK: - 저장 공간과 문제

extension API {
    public static let storage = Query<Storage>(get("/storage", patience: 40))
    public static func clear(storage part: String) -> Call { post("/storage/\(escape(part))/clear", patience: 60) }

    /// 일마다 따로 만든 작업 자리.
    public static let sites = Query<SiteSpace>(get("/site/space"))
    /// 사흘 넘게 안 쓴 자리만. 고친 것은 가지에 남는다.
    public static let cleanSites = post("/site/clean", ["days": 3], patience: 120)

    public static let backups = Query<BackupShelf>(get("/backup"))
    public static let makeBackup = post("/backup", patience: 120)
    public static func restore(backup: String) -> Call { post("/backup/restore", ["name": .string(backup), "confirm": true], patience: 120) }
    public static let cancelRestore = post("/backup/restore", ["on": false])
    /// 백업 파일의 몸.
    public static func body(of backup: Backup) -> Media? { Media("/backup/\(escape(backup.name))") }

    public static let checkup = Query<Checkup>(get("/diag"))
    /// 기록 파일까지 깊이 살핀다.
    public static let check = post("/diag/check", patience: 60)
    public static func report(without parts: Set<String>) -> Query<ReportDraft> {
        Query(get("/diag/send", ["skip": parts.isEmpty ? nil : parts.sorted().joined(separator: ",")]))
    }
}

// MARK: - 지운 것

extension API {
    /// 되돌릴 수 없다.
    public static func erase(_ row: Trash.Row) -> Call {
        switch row.kind {
        case .addon: post("/addons/\(escape(row.key))/purge")
        case .project: post("/trash/purge", ["project": .string(row.key)])
        case .memo, .thread: post("/trash/purge", [row.kind.rawValue: JSON(Int(row.key))])
        }
    }
}
