import Foundation

/// 파일을 어디서부터 볼지. 본체는 "project:이름", "thread:번호", "site:번호" 로 알아듣고, 빈 글은 작업 폴더 전체다.
public enum Root: Sendable, Hashable {
    case project(String)
    case thread(Int)
    case site(Int)
    case all

    /// 화면이 든 글에서. 앞말이 없으면 프로젝트 이름이다(이름에 : 이 든 프로젝트도 있다).
    public init(_ text: String) {
        let halves = text.split(separator: ":", maxSplits: 1).map(String.init)
        switch (halves.first, halves.count > 1 ? halves[1] : "") {
        case (nil, _): self = .all
        case ("project", let name) where !name.isEmpty: self = .project(name)
        case ("thread", let id): self = Int(id).map(Root.thread) ?? .project(text)
        case ("site", let id): self = Int(id).map(Root.site) ?? .project(text)
        default: self = .project(text)
        }
    }

    public var text: String {
        switch self {
        case .project(let name): "project:\(name)"
        case .thread(let id): "thread:\(id)"
        case .site(let id): "site:\(id)"
        case .all: ""
        }
    }

    public var name: String {
        switch self {
        case .project(let name): name
        case .thread: say("스레드의 파일")
        case .site: say("일하는 자리")
        case .all: say("작업 폴더")
        }
    }
}

/// 프로젝트에 묶인 작업 폴더들.
public struct Bounds: Readable {
    public struct Item: Sendable, Equatable, Identifiable {
        /// 컴퓨터 안의 자리. 뗄 때 쓴다.
        public var path: String
        public var name: String
        public var isRepository: Bool
        public var id: String { path }
    }

    public var items: [Item]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        items = json["all"].list.compactMap { row in
            row["path"].text.map { path in
                let last = path.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init)
                return Item(path: path, name: row["name"].text ?? last ?? path, isRepository: row["git"].on)
            }
        }
    }
}

/// 묶을 만한 폴더.
public struct Nook: Readable, Identifiable {
    public var path: String
    public var name: String
    /// "~/Work" 처럼 줄인 자리.
    public var place: String?
    public var id: String { path }

    public init?(_ json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.path = path
        name = json["name"].text ?? path
        place = json["short"].text
    }

    /// 사람이 창에서 고른 폴더.
    public init(_ url: URL) {
        path = url.path(percentEncoded: false)
        name = url.lastPathComponent
    }
}

/// 이 프로젝트의 일에 건네는 규칙. 저장소의 `plop.json` 에 적힌 것 위에 내가 정한 것이 덮인다.
public struct Rules: Readable {
    public var setup: [String]
    public var shared: [String]
    public var prefix: String?
    public var commit: String?
    /// 끝나면 올릴지 묻는다. 아니면 묻지 않는다.
    public var asksPull: Bool
    /// 따로 고르지 않은 일을 먼저 맡을 AI. 없으면 plop 이 정한다.
    public var engine: String?
    /// 저장소의 규칙 파일을 읽지 못한 까닭.
    public var fault: String?

    public init?(_ json: JSON) {
        guard case .object = json["rules"] else { return nil }
        let rules = json["rules"]
        setup = rules["setup"].texts
        shared = rules["shared"].texts
        prefix = rules["branch_prefix"].text
        commit = rules["commit"].text
        asksPull = rules["pr"].text != "never"
        engine = rules["engine"].text
        fault = json["repo_error"].line
    }
}

/// 폴더에 적혀 있는, 켜 볼 수 있는 것 하나.
public struct Script: Readable, Identifiable {
    public let id: String
    /// 어디에 적혀 있었나("package.json").
    public var from: String?

    public init?(_ json: JSON) {
        guard let name = json["name"].text else { return nil }
        id = name
        from = json["from"].text
    }
}

/// 이 컴퓨터에 켜져 있는 서버 하나.
public struct Served: Readable, Identifiable {
    /// 포트 번호.
    public let id: Int
    public var process: Int
    public var program: String
    public var url: URL?
    public var isMine: Bool
    public var title: String?
    public var terminal: String?
    public var job: Int?

    public init?(_ json: JSON) {
        guard let port = json["port"].int else { return nil }
        id = port
        process = json["pid"].int ?? 0
        program = json["proc"].text ?? ""
        url = json["url"].text.flatMap { URL(string: $0) }
        isMine = json["mine"].on
        title = json["title"].line ?? json["label"].line
        terminal = json["term"].text
        job = json["job"].ref
    }
}

/// 일에 붙는 도구들.
public struct Kit: Readable {
    public enum State: String, Sendable, CaseIterable {
        case auto, on, off

        public var name: String {
            switch self {
            case .auto: say("저절로")
            case .on: say("늘 붙이기")
            case .off: say("빼기")
            }
        }
    }

    public struct Tool: Sendable, Equatable, Identifiable {
        public let id: String
        public var about: String?
        public var state: State
    }

    public var tools: [Tool]
    /// 밖과 이어 주는 것. 저절로 붙이거나, 고른 것만 붙인다.
    public var links: [Tool]
    public var line: String?

    public init?(_ json: JSON) {
        guard case .array = json["items"] else { return nil }
        func read(_ list: JSON) -> [Tool] {
            list.list.compactMap { row in
                row["name"].text.map { Tool(id: $0, about: row["say"].line, state: row["state"].text.flatMap(State.init) ?? .auto) }
            }
        }
        tools = read(json["items"])
        links = read(json["mcp"])
        line = json["say"].line
    }

    public subscript(tool id: String) -> State {
        get { tools.first { $0.id == id }?.state ?? .auto }
        set { if let i = tools.firstIndex(where: { $0.id == id }) { tools[i].state = newValue } }
    }
}

/// 다른 앱(Claude, Codex)에서 하던 대화. 가져오면 스레드가 된다.
public struct Outside: Readable, Identifiable {
    public let id: String
    public var ai: AI
    public var engine: String
    public var title: String
    public var folder: String?
    public var at: Date?

    public init?(_ json: JSON) {
        guard let id = json["id"].text, let engine = json["engine"].text, let ai = AI.known(in: engine) else { return nil }
        self.id = id
        self.ai = ai
        self.engine = engine
        title = json["title"].line ?? json["first"].line ?? say("하던 대화")
        folder = (json["folder"].text ?? json["cwd"].text)?.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init)
        at = json["at"].date
    }
}

/// 파일 안에서 찾은 줄.
public struct Sighting: Readable, Identifiable {
    public var path: String
    public var line: Int
    public var text: String
    public var id: String { "\(path):\(line)" }
    public var name: String { path.split(separator: "/").last.map(String.init) ?? path }

    public init?(_ json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.path = path
        line = json["line"].int ?? 0
        text = (json["text"].text ?? "").trimmingCharacters(in: .whitespaces)
    }
}

/// 폴더에서 찾은 것: 이름이 맞는 파일과, 글이 맞는 줄.
public struct Sightings: Readable {
    public var names: [String]
    public var lines: [Sighting]
    /// 다 찾지 못하고 멈췄나.
    public var isCut: Bool

    public init?(_ json: JSON) {
        guard case .array = json["hits"] else { return nil }
        names = json["names"].texts
        lines = json["hits"].all()
        isCut = json["partial"].on
    }
}

/// 작업실의 줄에 붙는, GitHub 에 올린 요청의 짧은 표시.
public struct PullTag: Readable {
    public let id: Int
    public var state: Pull.State
    public var checks: Pull.Checks

    public init?(_ json: JSON) {
        guard let number = json["number"].int else { return nil }
        id = number
        state = json["state"].text.flatMap(Pull.State.init) ?? .open
        checks = json["checks"].text.flatMap(Pull.Checks.init) ?? .none
    }
}
