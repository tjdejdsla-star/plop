import Foundation

/// 쓰는 칸에서 보내는 것 하나.
public struct Line: Sendable, Equatable, Identifiable, Codable {
    public enum Mode: String, Sendable, Codable {
        /// 대화인지 일인지 plop 이 정한다.
        case auto
        /// 말로만 답하게.
        case ask
        /// 꼭 일로.
        case task
    }

    public struct Attachment: Sendable, Equatable, Codable {
        public var name: String
        /// "image/jpeg" 같은 것.
        public var type: String
        public var data: Data
        /// 목소리면 이 기기에서 받아쓴 글.
        public var transcript: String?

        public init(name: String, type: String, data: Data) {
            self.name = name
            self.type = type
            self.data = data
        }

        var body: JSON {
            var out: [String: JSON] = ["name": .string(name), "type": .string(type), "data": .string(data.base64EncodedString())]
            if let transcript { out["transcript"] = .string(transcript) }
            return .object(out)
        }
    }

    /// 말에서 @ 로 가리킨 것 하나.
    public enum Ref: Sendable, Hashable, Codable {
        case project(String)
        case thread(Int)
        case memo(Int)
        /// 그 일이 만든 파일.
        case file(job: Int)

        var body: JSON {
            switch self {
            case .project(let name): ["kind": "project", "id": .string(name)]
            case .thread(let id): ["kind": "thread", "id": .int(id)]
            case .memo(let id): ["kind": "memo", "id": .int(id)]
            case .file(let job): ["kind": "file", "id": .int(job)]
            }
        }
    }

    /// 두 번 닿아도 한 번만 받게 하는 표.
    public var id: String
    public var text: String
    public var mode: Mode
    public var files: [Attachment]
    /// 이 스레드에 이어서.
    public var thread: Int?
    /// 이 일에 대해서.
    public var job: Int?
    /// 이 프로젝트에서.
    public var project: String?
    /// 맡을 AI(엔진 이름)와 모델.
    public var engine: String?
    public var model: String?
    /// 이 폴더에서.
    public var folder: WorkFolder?
    public var level: String?
    public var effort: Effort?
    /// 어디서부터 고치기 시작하나(`Start.id`).
    public var start: String?
    /// 하는 중인 이 일을 멈추고 바뀐 말대로 하게.
    public var change: Int?
    /// 소식을 보내온 쪽에 하는 말.
    public var agent: String?
    /// @ 로 가리킨 것들.
    public var refs: [Ref]
    public var at: Date
    /// 같은 일을 따로 맡겨 견줄 AI 들("claude", "gemini:모델"). 둘 이상일 때만 견준다.
    public var race: [String]?
    /// 물음이어도 새 스레드로.
    public var isNew: Bool?
    /// 붙여 둔 다른 컴퓨터의 이름, 또는 덜 바쁜 데서 하라는 `Line.anyMac`.
    public var mac: String?

    public static let anyMac = "auto"
    var isRace: Bool { (race?.count ?? 0) > 1 }

    public init(
        _ text: String, mode: Mode = .auto, files: [Attachment] = [], thread: Int? = nil, job: Int? = nil, project: String? = nil,
        engine: String? = nil, model: String? = nil, folder: WorkFolder? = nil, level: Level? = nil, agent: String? = nil, refs: [Ref] = []
    ) {
        id = "app-" + UUID().uuidString.lowercased()
        self.text = text
        self.mode = mode
        self.files = files
        self.thread = thread
        self.job = job
        self.project = project
        self.engine = engine
        self.model = model
        self.folder = folder
        self.level = level?.rawValue
        self.agent = agent
        self.refs = refs
        at = Date()
    }

    var body: JSON {
        var out: [String: JSON] = ["text": .string(text), "mode": .string(mode.rawValue), "rid": .string(id)]
        if !files.isEmpty {
            out["files"] = .array(files.map(\.body))
        }
        if let thread { out["thread"] = .int(thread) }
        if let job { out["about"] = .int(job) }
        if let project { out["room"] = .string(project) }
        if isRace {
            out["engines"] = JSON(race ?? [])
        } else if let engine {
            out["engine"] = .string(model.map { "\(engine):\($0)" } ?? engine)
        }
        if isNew == true, thread == nil { out["new"] = true }
        if let mac { out["mac"] = .string(mac) }
        if let folder { out["folder"] = folder.body }
        if let level { out["perm"] = .string(level) }
        if let effort { out["effort"] = .string(effort.rawValue) }
        if let start { out["site"] = .string(start) }
        if let agent { out["to"] = .string(agent) }
        if !refs.isEmpty { out["refs"] = .array(refs.map(\.body)) }
        return .object(out)
    }
}

/// 보낸 말을 본체가 받은 표.
public struct Sent: Readable {
    public struct Part: Sendable, Equatable {
        public var job: Int
        public var thread: Int?
        public var title: String?
    }
    public var talk: Int?
    public var reply: Int?
    public var thread: Int?
    public var parts: [Part]
    /// 지금 하는 답이 끝나면 보낸다.
    public var isHeld: Bool
    /// 다른 컴퓨터가 받았으면 그 이름. 그때 위의 번호들은 모두 그쪽 것이다.
    public var mac: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        talk = json["talk"]["id"].int
        reply = json["talk"]["reply_id"].int ?? json["route"]["reply_id"].int
        thread = json["thread"].ref
        parts = json["parts"].list.compactMap { p in p.ref.map { Part(job: $0, thread: p["thread"].ref, title: p["title"].line) } }
        isHeld = json["held"].on
        mac = json["mac"].line
    }
}

/// 답이 끝나길 기다리는 말.
public struct Held: Readable, Identifiable {
    public enum State: String, Sendable { case wait, sent, skipped, failed, canceled }
    public enum Cause: String, Sendable { case limit, join, offline, restart, noAI = "none" }

    public let id: Int
    public var text: String
    public var at: Date?
    public var state: State
    /// 왜 기다리나.
    public var cause: Cause?
    /// 건너뛰었거나 안 된 까닭.
    public var note: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].int, let text = json["title"].line ?? json["text"].line else { return nil }
        self.id = id
        self.text = text
        at = json["at"].date
        state = json["state"].text.flatMap(State.init) ?? .wait
        cause = json["why"].text.flatMap(Cause.init)
        note = json["note"].line
    }
}

// MARK: - 홈의 말

extension API {
    public static func send(_ line: Line) -> Query<Sent> {
        if let job = line.change { return Query(change(job: job, line.text)) }
        // 사진과 영상이 붙으면 폰에서 올리는 데 오래 걸린다
        return Query(post(line.isRace ? "/race" : "/capture", line.body, patience: line.files.isEmpty ? 30 : 300))
    }

    /// 쓰는 중인 답을 여기까지로 멈춘다. 지금까지 쓴 글은 남는다.
    public static func stop(talk: Int) -> Call { post("/talk/\(talk)/stop") }
    /// 말과 답, 거기서 나온 일을 다른 스레드로. `thread` 가 nil 이면 새 스레드로. 답은 옮겨 간 스레드.
    public static func move(talk: Int, to thread: Int?) -> Query<Int> {
        Query(post("/talk/\(talk)/move", thread.map { ["thread": .int($0)] } ?? ["new": true])) { $0["thread"].ref }
    }

    /// 말이 하나로 이어지는 것을 끊고 새로 시작한다.
    public static let newTalk = post("/talk/new")
    public static func undo(talk: Int) -> Call { post("/capture/undo", ["id": .int(talk)]) }

    public enum HeldAct: String, Sendable { case drop, first, go }
    public static func held(_ id: Int, _ act: HeldAct) -> Call { post("/held/\(id)", ["act": .string(act.rawValue)]) }
}

// MARK: - 스레드

extension API {
    public enum ThreadAct: String, Sendable { case delete, restore, archive, unarchive, pin, unpin, seen, unseen }

    public static func thread(_ id: Int) -> Query<Detail> { Query(get("/threads/\(id)", ["steps": "3", "cards": "3"])) }

    public static func threads(project: String? = nil, archived: Bool = false, limit: Int = 60) -> Query<[Chat]> {
        .list(get("/threads", ["project": project, "archived": archived ? "1" : nil, "limit": String(limit)]), at: "threads")
    }

    public static func pin(thread: Int, _ on: Bool) -> Call { post("/threads/\(thread)/pin", ["on": .bool(on)]) }
    public static func archive(thread: Int, _ on: Bool) -> Call { post("/threads/\(thread)/archive", ["on": .bool(on)]) }
    public static func note(thread: Int, _ text: String) -> Call { post("/threads/\(thread)/memo", ["text": .string(text)]) }
    public static func rename(thread: Int, _ title: String) -> Call { post("/threads/\(thread)/rename", ["title": .string(title)]) }
    /// 프로젝트에서 빼려면 nil.
    public static func move(thread: Int, to project: String?) -> Call { post("/threads/\(thread)/move", ["project": .string(project ?? "")]) }
    public static func seen(thread: Int) -> Call { post("/threads/\(thread)/seen") }
    public static func later(thread: Int, until: Date?) -> Call {
        post("/threads/\(thread)/later", ["until": JSON(until.map { $0.timeIntervalSince1970.rounded() })])
    }
    public static func delete(thread: Int, force: Bool = false) -> Call { post("/threads/\(thread)/delete", ["force": .bool(force)]) }
    public static func restore(thread: Int) -> Call { post("/threads/\(thread)/restore") }
    public static func all(_ act: ThreadAct, threads: [Int]) -> Call {
        post("/threads/bulk", ["do": .string(act.rawValue), "ids": .array(threads.map(JSON.int))])
    }

    /// 여기서부터 다시 말하기. 그 뒤의 말은 새 스레드로 옮겨 둔다.
    public static func rewind(thread: Int, talk: Int) -> Query<Rewound> {
        Query(post("/threads/\(thread)/rewind", ["talk": .int(talk)]))
    }

    public static func block(thread: Int) -> Query<Busy> { Query(get("/threads/\(thread)/delete-info")) }
    public static func block(project: String) -> Query<Busy> { Query(get("/projects/delete-info", ["name": project])) }
}

/// 말을 되돌린 뒤.
public struct Rewound: Readable {
    /// 쓰는 칸에 다시 넣을 말.
    public var text: String?
    public var old: Int?
    public var line: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        text = json["text"].text
        old = json["old_thread"].ref
        line = json["say"].line
    }
}

/// 지워도 되는지.
public struct Busy: Readable {
    public var isRunning: Bool
    public var canClose: Bool
    public var why: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isRunning = json["running"].on || json["busy"].on
        canClose = json["can_close"].bool ?? true
        why = json["why"].line
    }
}

// MARK: - 작업실

extension API {
    public static let bench = Query<[Bench]>.list(get("/workbench"), at: "items")
    /// 쓰다 만 말을 남긴다. 다른 기기가 먼저 고쳤으면 거절된다(409).
    public static func draft(thread: Int, _ text: String, rev: Int) -> Query<Int> {
        Query(post("/workbench/\(thread)/draft", ["text": .string(text), "rev": .int(rev)])) { $0["rev"].int }
    }
}

// MARK: - 프로젝트

extension API {
    public static let projects = Query<[Project]>.list(get("/projects/cards"), at: "projects")
    public static func add(project: String, about: String?) -> Call {
        post("/projects", ["name": .string(project), "about": JSON(about), "state": "on"])
    }
    public static func rename(project: String, to name: String) -> Call { post("/projects/rename", ["from": .string(project), "to": .string(name)]) }
    public static func pin(project: String, _ on: Bool) -> Call { post("/projects/pin", ["name": .string(project), "on": .bool(on)]) }
    public static func delete(project: String, force: Bool = false) -> Call {
        post("/projects/delete", ["name": .string(project), "force": .bool(force)])
    }
    public static func restore(project: String) -> Call { post("/projects/restore", ["name": .string(project)]) }

    public static func room(_ project: String, before: Date? = nil) -> Query<RoomPage> {
        Query(get("/project/\(escape(project))/room", ["desktop": "1", "before": before.map { String($0.timeIntervalSince1970) }]))
    }

    /// 여러 스레드에 한꺼번에 나눠 맡긴다.
    public static func assign(project: String, _ text: String, to targets: [Target], engine: String? = nil, level: Level? = nil) -> Call {
        post(
            "/project/\(escape(project))/assign",
            ["text": .string(text), "targets": .array(targets.map(\.body)), "engine": JSON(engine), "perm": JSON(level?.rawValue)], patience: 60)
    }

    public struct Target: Sendable, Hashable {
        /// 있는 스레드. 없으면 `title` 로 새로 연다.
        public var thread: Int?
        public var title: String?
        /// 이 스레드에만 하는 말.
        public var words: String?
        public var engine: String?

        public init(thread: Int? = nil, title: String? = nil, words: String? = nil, engine: String? = nil) {
            self.thread = thread
            self.title = title
            self.words = words
            self.engine = engine
        }

        var body: JSON {
            var out: [String: JSON] = [:]
            if let thread { out["id"] = .int(thread) } else { out["title"] = JSON(title) }
            if let words { out["instruction"] = .string(words) }
            if let engine { out["engine"] = .string(engine) }
            return .object(out)
        }
    }

    public static let trash = Query<Trash>(get("/trash"))
    public static let emptyTrash = post("/trash/purge", ["all": true])
}
