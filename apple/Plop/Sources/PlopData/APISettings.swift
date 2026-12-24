import Foundation

// MARK: - AI 와 사용량

extension API {
    public static let engines = Query<Engines>(get("/engines", ["models": "1"], patience: 40))
    /// 새로 깐 AI 를 찾아본다.
    public static let findEngines = post("/engines/scan", patience: 60)
    public enum EngineAct: String, Sendable { case install, login, open }
    public static func connect(engine id: String, _ act: EngineAct) -> Call {
        post("/engines/connect", ["id": .string(id), "do": .string(act.rawValue)], patience: 60)
    }
    /// 어떤 일을 누구에게 먼저 맡길지. 앞의 것이 쉬면 다음 것이 한다.
    public static func set(role: Engines.Role, _ order: [Engines.Seat]) -> Call {
        post("/engines", ["roles": [role.rawValue: .array(order.map(\.body))]])
    }
    public static func set(choosing: Engines.Choosing? = nil, saving: Engines.Saving? = nil) -> Call {
        var route: [String: JSON] = [:]
        if let choosing { route["mode"] = .string(choosing.rawValue) }
        if let saving { route["save"] = .string(saving.rawValue) }
        return post("/engines", ["route": .object(route)])
    }

    public static let refreshUsage = Query<Usage.Again>(post("/usage/refresh", patience: 60))
    /// 한도 때문에 대신 한 일을 원래 맡을 AI 로 다시 하거나, 그대로 둔다.
    public static func redo(_ job: Int, again: Bool) -> Call { post("/redo/\(job)", ["act": .string(again ? "go" : "drop")]) }
    public static func readUsage(_ on: Bool) -> Call { post("/usage/settings", ["read": .bool(on)]) }
}

// MARK: - 허용과 권한

extension API {
    /// 단계를 어디에 매기나.
    public enum Reach: Sendable, Hashable {
        case everywhere
        case project(String)
        case thread(Int)
        case job(Int)
        case engine(String)
    }

    public static let permission = Query<Permission>(get("/permissions"))

    /// `level` 이 nil 이면 따로 정한 것을 없애고 전체를 따른다.
    public static func set(level: Level?, for reach: Reach) -> Call {
        let level = JSON.string(level?.rawValue ?? "base")
        let body: JSON =
            switch reach {
            case .everywhere: ["level": level]
            case .project(let name): ["project_level": ["project": .string(name), "level": level]]
            case .thread(let id): ["thread_level": ["thread": .int(id), "level": level]]
            case .job(let id): ["job_level": ["job": .int(id), "level": level]]
            case .engine(let id): ["engine_level": ["engine": .string(id), "level": level]]
            }
        return post("/permissions", body)
    }

    public static func set(mode: Permission.Mode, for kind: String) -> Call { post("/permissions", ["modes": [kind: .string(mode.rawValue)]]) }
    public static func wait(minutes: Int) -> Call { post("/permissions", ["ask_wait_min": .int(minutes)]) }

    /// 다시 묻지 않기로 한 것들.
    public static let remembered = Query<[Grant]>.list(get("/remembered"), at: "items")
    public static func forget(grant: String) -> Call { post("/remembered/forget", ["sig": .string(grant)]) }
    public static let forgetAllGrants = post("/remembered/forget", ["all": true])
    /// 검토하던 AI 가 막은 것을 하루 안에 한 번만 지나가게 한다.
    public static func pass(_ id: Int) -> Call { post("/permissions/pass", ["id": .int(id)]) }
    public static func permissionLog(days: Int = 7) -> Query<[Passed]> { .list(get("/permissions/log", ["days": String(days)]), at: "rows") }
}

// MARK: - 폰과 알림

extension API {
    public static let phones = Query<Phones>(get("/internal/link"))
    public static let pair = Query<Pairing>(post("/internal/link/pair"), at: "pairing")
    public static let stopPairing = post("/internal/link/cancel")
    /// 내 Apple 계정의 폰에 건넬 말. 앱이 묻는다.
    public static let family = Query<FamilyWord>(post("/internal/link/family"))
    public static func family(_ on: Bool) -> Call { post("/internal/link/family", ["on": .bool(on)]) }
    public static func forget(phone: String) -> Call { post("/internal/link/forget", ["id": .string(phone)]) }
    public static func relay(_ on: Bool) -> Call { post("/internal/link/relay", ["on": .bool(on)]) }

    public static func set(notice: NoticeChange) -> Call { post("/notify/settings", notice.body) }

    public enum NoticeChange: Sendable, Hashable {
        /// 조용히 할 시간. nil 이면 늘 알린다.
        case quiet(String?)
        case done(Notice.When)
        case problem(Notice.When)
        case news(Notice.When)
        case view(Notice.View)
        case sound(Notice.Sound)
        /// 알림에 내용을 적지 않는다.
        case hides(Bool)
        case folds(Bool)
        case tellsOutside(Bool)

        var body: JSON {
            switch self {
            case .quiet(let span): ["quiet": .string(span ?? "")]
            case .done(let when): ["done": .string(when.rawValue)]
            case .problem(let when): ["problem": .string(when.rawValue)]
            case .news(let when): ["news": .string(when.rawValue)]
            case .view(let view): ["news_view": .string(view.rawValue)]
            case .sound(let sound): ["sound": .string(sound.rawValue)]
            case .hides(let on): ["hide": .bool(on)]
            case .folds(let on): ["fold": .bool(on)]
            case .tellsOutside(let on): ["outside": .bool(on)]
            }
        }
    }

    public static func mute(project: String, _ on: Bool) -> Call { post("/notify/mute", ["project": .string(project), "on": .bool(on)]) }
    public static func mute(thread: Int, _ on: Bool) -> Call { post("/notify/mute", ["thread": .int(thread), "on": .bool(on)]) }
    public static let noticesSeen = post("/notif/seen")
    /// 이 폰으로 알림을 받는다.
    public static func register(push token: String, isTest: Bool) -> Call {
        post("/push/register", ["token": .string(token), "env": isTest ? "sandbox" : "production"])
    }
    /// 이 기기가 받을 알림. 기기는 iOS 가 준 번호로 부른다.
    public static func take(of device: String) -> Query<Notice.Take> {
        Query(get("/push/device", ["device": device])) { $0["take"].text.flatMap(Notice.Take.init) }
    }
    public static func set(take: Notice.Take, of device: String) -> Query<Notice.Take> {
        Query(post("/push/device", ["device": .string(device), "take": .string(take.rawValue)])) { $0["take"].text.flatMap(Notice.Take.init) }
    }
    /// 답은 몇 곳으로 보냈는지.
    public static let testPush = Query<Int>(post("/push/test")) { $0["sent"].int }
}

// MARK: - 처음, 새 판, 나

extension API {
    public static func finishFirstRun(level: Level, allowsNotice: Bool?) -> Call {
        post("/firstrun", ["perm": .string(level.rawValue), "notify": JSON(allowsNotice)])
    }
    public static let closeFirstRun = post("/firstrun/todo", ["close": true])
    /// 첨부 파일과 새 자료를 두는 폴더. 줄여 적은 길("~/…").
    public static let keptAt = Query<String>(get("/firstrun")) { $0["storage"]["short"].text }

    public static let update = Query<Update>(get("/update"))
    public enum UpdateAct: String, Sendable { case check, apply, undo }
    public static func update(_ act: UpdateAct) -> Call { post("/update/\(act.rawValue)", patience: 120) }
    public static func set(autoUpdate on: Bool) -> Call { post("/update/settings", ["auto": .string(on ? "night" : "ask")]) }
    public static func set(betaUpdate on: Bool) -> Call { post("/update/settings", ["channel": .string(on ? "beta" : "stable")]) }

    public static func set(depth: Depth) -> Call { post("/report/level", ["report_level": .string(depth.rawValue)]) }

    public static let sheets = Query<[Sheet]>.list(get("/memory"), at: "sheets")
    public static func sheet(_ id: String) -> Query<Sheet> { Query(get("/memory/\(escape(id))")) }
    /// 다른 데서 먼저 고쳤으면 거절된다(409).
    public static func write(sheet id: String, _ text: String, version: String?) -> Query<Sheet> {
        Query(post("/memory/\(escape(id))", ["text": .string(text), "ver": JSON(version)]))
    }
    public static func fix(problem: String) -> Call { post("/diag/fix", ["id": .string(problem)], patience: 60) }
}

// MARK: - 파일, 찾기, 터미널

extension API {
    public static func folder(_ path: String, in root: String) -> Query<Folder> { Query(get("/files", ["where": Root(root).text, "path": path])) }
    public static func page(_ path: String, in root: String) -> Query<Page> { Query(get("/files/read", ["where": Root(root).text, "path": path])) }
    /// 고친 글을 남기고 새 표를 받는다. 다른 데서 먼저 고쳤으면 거절된다(409).
    public static func write(_ path: String, in root: String, _ text: String, tag: String?) -> Query<String> {
        Query(post("/files/write", ["where": .string(Root(root).text), "path": .string(path), "text": .string(text), "etag": JSON(tag)])) { $0["etag"].text }
    }

    public static func find(_ text: String, in kind: Found.Kind? = nil, limit: Int = 40) -> Query<Findings> {
        Query(get("/find", ["q": text, "where": kind?.rawValue, "limit": String(limit)]))
    }

    public static let terminals = Query<[Terminal]>.list(get("/term"), at: "terms")
    public static func openTerminal(in folder: String?, run: String? = nil, columns: Int, rows: Int) -> Query<Terminal> {
        Query(post("/term", ["where": JSON(folder), "run": JSON(run), "cols": .int(columns), "rows": .int(rows)]))
    }
    /// 새로 나온 것이 있을 때까지 잠깐 기다렸다가 답한다.
    public static func output(terminal: String, since: Int) -> Query<Output> {
        Query(get("/term/\(escape(terminal))", ["since": String(since), "wait": "20"], patience: 35))
    }
    public static func type(terminal: String, _ data: String) -> Call { post("/term/\(escape(terminal))/input", ["data": .string(data)]) }
    public static func resize(terminal: String, columns: Int, rows: Int) -> Call {
        post("/term/\(escape(terminal))/resize", ["cols": .int(columns), "rows": .int(rows)])
    }
    public static func rename(terminal: String, _ title: String) -> Call { post("/term/\(escape(terminal))", ["title": .string(title)]) }
    public static func close(terminal: String) -> Call { post("/term/\(escape(terminal))/close") }
}

// MARK: - 사이트와 GitHub

extension API {
    public static func branches(job: Int) -> Query<[Branch]> { .list(get("/site/\(job)"), at: "sites") }
    public static func merge(job: Int) -> Call { post("/site/\(job)/merge", patience: 120) }
    public static func drop(job: Int, deletesBranch: Bool) -> Call { post("/site/\(job)/drop", ["branch": .bool(deletesBranch)], patience: 60) }
    public static func undoMerge(job: Int) -> Call { post("/site/\(job)/undo", patience: 60) }

    public static let gitHub = Query<GitHub>(get("/gh"))
    public static func pulls(job: Int) -> Query<[Pull]> { .list(get("/site/\(job)/pr", patience: 40), at: "prs") }
}

// MARK: - 그림과 파일의 몸

extension API {
    /// 그림, 영상, 파일의 몸. `bytes` 를 주면 그 도막만(영상을 넘겨 볼 때).
    public static func media(_ media: Media, bytes: Range<Int>? = nil) -> Call {
        var call = Call(.get, media.path, patience: 60)
        if let bytes, !bytes.isEmpty { call.headers["range"] = "bytes=\(bytes.lowerBound)-\(bytes.upperBound - 1)" }
        return call
    }
}
