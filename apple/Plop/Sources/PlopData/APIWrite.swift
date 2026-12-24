import Foundation

// 쓰는 칸과 대화에서만 묻는 것들.

/// `@` 나 `/` 로 고르는 것 하나.
public struct Hit: Readable, Hashable, Identifiable {
    public enum Kind: String, Sendable { case project, thread, memo, file, snippet, start }

    public var kind: Kind
    public var key: String
    public var title: String
    public var line: String?
    /// 고르면 쓰는 칸에 들어갈 글(자주 쓰는 것).
    public var insert: String?

    public var id: String { "\(kind.rawValue):\(key)" }

    public init?(_ json: JSON) {
        guard let kind = json["kind"].text.flatMap(Kind.init), let key = json["id"].text, let title = json["label"].line else { return nil }
        self.kind = kind
        self.key = key
        self.title = title
        line = json["sub"].line ?? json["project"].line
        insert = json["insert"].text
    }

    /// 말에 `@` 로 가리킨 것. 자주 쓰는 것이면 nil.
    public var ref: Line.Ref? {
        switch kind {
        case .project: .project(key)
        case .thread: Int(key).map(Line.Ref.thread)
        case .memo: Int(key).map(Line.Ref.memo)
        case .file: Int(key).map { .file(job: $0) }
        case .snippet, .start: nil
        }
    }
}

/// 일할 폴더 하나. 본체가 찾아 준 것만 고를 수 있다.
public struct WorkFolder: Readable, Hashable, Identifiable, Codable {
    public var path: String
    /// 그사이 다른 폴더로 바뀌지 않았는지 본체가 견주는 표.
    var stamp: String?
    public var name: String
    /// 무슨 폴더인지("Git", "문서").
    public var kind: String?
    public var id: String { path }

    public init?(_ json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.path = path
        stamp = json["stamp"].text
        name = json["name"].line ?? path.split(separator: "/").last.map(String.init) ?? path
        kind = json["kind"].line
    }

    var body: JSON { ["path": .string(path), "stamp": JSON(stamp), "refs": []] }
}

/// 어디서부터 고치기 시작하나(전문가용).
public struct Start: Readable, Hashable, Identifiable {
    public enum Way: Hashable, Sendable {
        /// 새 가지에서.
        case fresh
        /// 원본에서 바로.
        case direct
        /// 앞의 일이 쓰던 가지에 이어서.
        case reuse(job: Int, branch: String?)
    }

    public let id: String
    public var way: Way
    public var title: String?
    public var isUsual: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        switch id {
        case "new": way = .fresh
        case "direct": way = .direct
        default:
            guard let job = json["job"].int else { return nil }
            way = .reuse(job: job, branch: json["branch"].text)
        }
        title = json["title"].line
        isUsual = json["default"].on
    }
}

extension API {
    // MARK: 쓰는 동안 고르기

    public static func mention(_ word: String) -> Query<[Hit]> { .list(get("/mention", ["q": word]), at: "items") }
    public static func slash(_ word: String, project: String? = nil) -> Query<[Hit]> {
        .list(get("/slash", ["q": word, "project": project]), at: "items")
    }
    /// 자주 쓰는 부탁으로 저장한다.
    public static func keep(habit text: String, project: String?) -> Call { post("/snippets", ["text": .string(text), "project": JSON(project)]) }

    /// 고를 수 있는 폴더. `words` 는 찾는 이름이나 길.
    public static func folders(_ words: String, project: String?, thread: Int?) -> Query<[WorkFolder]> {
        .list(
            post("/workfolders", ["browse": true, "query": .string(words), "project": JSON(project), "thread": JSON(thread)], patience: 30),
            at: "items")
    }

    public static let starts = Query<[Start]>.list(get("/site/options"), at: "options")

    // MARK: 스레드

    /// 앞의 흐름을 들고 새 스레드에서 다르게 해 본다. 답은 새 스레드.
    public static func fork(thread: Int, after job: Int?, _ text: String) -> Query<Int> {
        Query(post("/threads/\(thread)/fork", ["text": .string(text), "job": JSON(job)], patience: 60)) { $0["thread"].ref }
    }

    /// 대화가 아니라 일에만 적힌 말로 되돌아가기.
    public static func rewind(thread: Int, ask job: Int) -> Query<Rewound> {
        Query(post("/threads/\(thread)/rewind", ["ask": .int(job)]))
    }

    /// 무엇이 되면 끝인지. 비어 있으면 정하지 않은 것이다.
    public static func goal(thread: Int) -> Query<String> { Query(get("/threads/\(thread)/done_when")) { $0["done_when"].text ?? "" } }
    public static func set(goal: String, thread: Int) -> Call { post("/threads/\(thread)/done_when", ["text": .string(goal)]) }

    // MARK: 일

    /// 하던 것을 멈추고 바뀐 말대로 이어 하게 한다.
    static func change(job: Int, _ text: String) -> Call { post("/jobs/\(job)/change", ["text": .string(text)]) }
    /// 기다리는 일을 맨 앞으로.
    public static func first(job: Int) -> Call { post("/jobs/\(job)/now") }
    /// 결과를 볼 수 있는 링크. 날이 지나면 저절로 닫힌다.
    public static func link(job: Int, days: Int) -> Query<URL> {
        Query(post("/share", ["job": .int(job), "days": .int(days)], patience: 40)) { $0["url"].text.flatMap(Web.init)?.url }
    }
    /// 그 일을 맡은 AI 와 터미널에서 이어 하기. 답은 새 터미널.
    public static func terminal(job: Int) -> Query<String> { Query(post("/jobs/\(job)/terminal")) { $0["term"].text ?? $0["term"]["id"].text } }

    public static func trail(job: Int) -> Query<Trail> { Query(get("/jobs/\(job)/trace")) }
    /// 줄여 보인 것의 온전한 글.
    public static func output(job: Int, at index: Int) -> Query<String> {
        Query(get("/jobs/\(job)/trace/out", ["i": String(index)])) { $0["out"].text ?? "" }
    }
}

/// 일이 지나온 길: 차례마다 맡은 AI, 쓴 도구, 고친 파일.
public struct Trail: Readable {
    public struct Deed: Sendable, Equatable, Identifiable {
        /// 온전한 글을 물을 때 쓰는 차례.
        public var id: Int
        public var text: String
        public var out: String?
        public var hasFailed: Bool
        public var seconds: Double?
        /// 줄여서 왔다. 더 있다.
        public var isCut: Bool
    }

    public struct Round: Sendable, Equatable, Identifiable {
        public var id: Int
        public var worker: Worker?
        public var from: Date?
        public var to: Date?
        public var tokens: Int
        /// 무엇을 몇 번 썼는지 한 줄.
        public var line: String?
        public var deeds: [Deed]
        public var files: [String]
    }

    public var rounds: [Round]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        rounds = json["steps"].list.enumerated().map { index, step in
            Round(
                id: index, worker: Worker(step), from: step["started"].date, to: step["finished"].date, tokens: step["tokens"].int ?? 0,
                line: step["tools_say"].line, deeds: Self.deeds(step["cmds"]),
                files: step["files"].list.compactMap { $0.text ?? $0["path"].text })
        }
    }

    private static func deeds(_ json: JSON) -> [Deed] {
        json.list.enumerated().compactMap { index, row in
            guard let text = row["cmd"].text else { return nil }
            return Deed(
                id: index, text: text, out: row["out"].text, hasFailed: row["error"].on, seconds: row["secs"].double, isCut: row["more"].on)
        }
    }
}
