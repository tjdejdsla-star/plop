import Foundation

// MARK: - 프로젝트의 폴더와 규칙

extension API {
    private static func project(_ name: String, _ part: String) -> String { "/project/\(escape(name))/\(part)" }

    public static func bounds(_ project: String) -> Query<Bounds> { Query(get(self.project(project, "folders"))) }
    public static func bind(_ folder: String, to project: String) -> Call { post(self.project(project, "folders"), ["add": .string(folder)]) }
    public static func unbind(_ folder: String, from project: String) -> Call {
        post(self.project(project, "folders"), ["remove": .string(folder)])
    }
    /// GitHub 의 것을 받아 와 묶는다. 큰 저장소는 몇 분 걸린다.
    public static func clone(_ address: String, into project: String) -> Call {
        post(self.project(project, "folders"), ["clone": .string(address)], patience: 600)
    }

    /// 이 컴퓨터의 폴더 가운데서 찾는다. 빈 글이면 요즘 쓴 폴더.
    public static func nooks(_ text: String, for project: String?) -> Query<[Nook]> {
        .list(post("/workfolders", ["browse": true, "query": .string(text), "project": JSON(project)]), at: "items")
    }

    public static func rules(_ project: String) -> Query<Rules> { Query(get(self.project(project, "rules"))) }
    /// 폴더를 살펴 알맞은 규칙을 짐작한다.
    public static func guess(rules project: String) -> Query<Rules> {
        Query(get(self.project(project, "rules/guess"), patience: 60)) { Rules($0["rules"].isNull ? ["rules": $0] : $0) }
    }

    public enum RuleChange: Sendable, Hashable {
        case setup([String])
        case shared([String])
        case prefix(String)
        case commit(String)
        case asksPull(Bool)
        case engine(String?)

        /// 비우면 내가 정한 것을 걷어서 저장소에 적힌 대로 돌아간다.
        var body: JSON {
            switch self {
            case .setup(let lines): ["setup": lines.isEmpty ? nil : JSON(lines)]
            case .shared(let lines): ["shared": lines.isEmpty ? nil : JSON(lines)]
            case .prefix(let text): ["branch_prefix": text.isEmpty ? nil : .string(text)]
            case .commit(let text): ["commit": text.isEmpty ? nil : .string(text)]
            case .asksPull(let on): ["pr": on ? "ask" : "never"]
            case .engine(let id): ["engine": JSON(id)]
            }
        }
    }
    public static func set(rule: RuleChange, for project: String) -> Call { post(self.project(project, "rules"), rule.body) }

    // MARK: 켜 보기

    public static func scripts(_ project: String) -> Query<[Script]> { .list(get(self.project(project, "scripts")), at: "scripts") }
    /// 터미널에서 돌린다. 답은 그 터미널.
    public static func run(_ script: String, in project: String) -> Query<String> {
        Query(post(self.project(project, "scripts/run"), ["name": .string(script)])) { $0["term"].text }
    }
    public static let ports = Query<[Served]>.list(get("/ports"), at: "ports")
    public static func stop(_ port: Served) -> Call {
        // plop 이 켠 것은 터미널째 닫아야 다시 켜지지 않는다
        if let terminal = port.terminal { return close(terminal: terminal) }
        return post("/ports/kill", ["port": .int(port.id), "pid": .int(port.process)])
    }

    // MARK: 도구

    public static func kit(_ project: String) -> Query<Kit> { Query(get(self.project(project, "tools"))) }
    public static func set(kit: Kit, for project: String) -> Call {
        post(self.project(project, "tools"), [
            "tools": JSON(kit.tools.filter { $0.state == .on }.map(\.id)),
            "tools_off": JSON(kit.tools.filter { $0.state == .off }.map(\.id)),
        ])
    }
    /// nil 이면 도로 저절로.
    public static func set(links: [String]?, for project: String) -> Call {
        post(self.project(project, "tools"), ["mcp": links.map { JSON($0) } ?? nil])
    }
}

// MARK: - 파일에 하는 것

extension API {
    public static func spots(_ text: String, in root: String, most: Int = 80) -> Query<Sightings> {
        Query(get("/files/search", ["where": Root(root).text, "q": text, "max": String(most)], patience: 30))
    }
    public static func rename(file path: String, in root: String, to name: String) -> Call {
        post("/files/rename", ["where": .string(Root(root).text), "path": .string(path), "to": .string(name)])
    }
    /// 작업 폴더의 정리대기 폴더로 옮긴다.
    public static func trash(file path: String, in root: String) -> Call {
        post("/files/trash", ["where": .string(Root(root).text), "path": .string(path)])
    }

    /// 파일의 몸 그대로. 폴더면 하나로 묶은 것.
    public static func body(of path: String, in root: String, isFolder: Bool = false) -> Media? {
        Media(get(isFolder ? "/files/zip" : "/files/raw", ["where": Root(root).text, "path": path]).path)
    }

    /// 크게 보거나 다른 앱에 건넬 때의 같은 파일. 폴더는 하나로 묶인다.
    public static func show(of path: String, in root: String, isFolder: Bool = false) -> Show? {
        let name = path.split(separator: "/").last.map(String.init) ?? Root(root).name
        let kind: Show.Kind =
            switch name.split(separator: ".").last?.lowercased() ?? "" {
            case _ where isFolder: .file
            case "png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "avif": .image
            case "mp4", "mov", "m4v", "webm": .video
            case "mp3", "m4a", "wav", "aac", "ogg", "flac": .audio
            case "pdf": .pdf
            default: .file
            }
        let file = body(of: path, in: root, isFolder: isFolder)
        return Show(["url": JSON(file?.path), "name": .string(isFolder ? "\(name).zip" : name), "kind": .string(kind.rawValue)])
    }
}

// MARK: - 다른 앱에서 하던 대화

extension API {
    /// 빈 글이면 요즘 나눈 것부터.
    public static func outside(_ text: String) -> Query<[Outside]> {
        text.isEmpty ? .list(get("/import/sessions", patience: 40), at: "sessions") : .list(get("/chats", ["q": text], patience: 40), at: "items")
    }
    /// 스레드로 가져온다. 답은 그 스레드의 번호.
    public static func bring(_ chat: Outside) -> Query<Int> {
        Query(post("/import/session", ["engine": .string(chat.engine), "id": .string(chat.id)], patience: 60)) { $0["thread"].ref }
    }
}
