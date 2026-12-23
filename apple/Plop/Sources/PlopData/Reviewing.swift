import Foundation

/// 파일이나 그 안의 한 덩이만 되돌려 둔 것. 다시 넣을 수 있다.
public struct Taken: Readable, Identifiable {
    /// 바뀐 글에서의 덩이의 자리: 옛 줄과 새 줄.
    public struct Spot: Sendable, Hashable {
        public var old: Int
        public var new: Int

        public init(old: Int, new: Int) {
            self.old = old
            self.new = new
        }
    }

    /// 되돌린 커밋.
    public let id: String
    public var site: String?
    public var path: String
    /// 없으면 파일째 되돌렸다.
    public var spot: Spot?
    public var at: Date?
    public var name: String { path.split(separator: "/").last.map(String.init) ?? path }

    public init?(_ json: JSON) {
        guard let id = json["commit"].text, let path = json["path"].text else { return nil }
        self.id = id
        self.path = path
        site = json["site"].text
        at = json["at"].date
        if let old = json["hunk"]["old"].int, let new = json["hunk"]["new"].int { spot = Spot(old: old, new: new) }
    }
}

/// 바뀐 줄에 붙여 둔 메모.
public struct LineNote: Readable, Identifiable {
    public enum State: String, Sendable { case open, sent, done }

    public let id: Int
    public var path: String
    public var line: Int
    public var quote: String?
    public var text: String
    public var state: State

    public init?(_ json: JSON) {
        guard let id = json["id"].int, json["at"]["kind"].text == "line", let path = json["at"]["path"].text else { return nil }
        self.id = id
        self.path = path
        line = json["at"]["line"].int ?? 0
        quote = json["at"]["quote"].text
        text = json["say"].text ?? ""
        state = json["state"].text.flatMap(State.init) ?? .open
    }

    /// 본체의 답을 기다리는 동안 보일 것.
    public init(id: Int, path: String, line: Int, quote: String?, text: String) {
        (self.id, self.path, self.line, self.quote, self.text, state) = (id, path, line, quote, text, .open)
    }
}

/// 원본에 합치면 부딪히는 곳. 두 쪽의 글이 나란히 있다.
public struct Overlap: Readable {
    public struct Spot: Sendable, Equatable {
        public var line: Int
        public var origin: [String]
        public var job: [String]
    }

    public struct File: Sendable, Equatable, Identifiable {
        public var site: String?
        public var path: String
        public var spots: [Spot]
        public var id: String { "\(site ?? ""):\(path)" }
        public var name: String { path.split(separator: "/").last.map(String.init) ?? path }
    }

    public var files: [File]
    /// 못 들어간 까닭 한 줄.
    public var line: String?
    /// 원본에 저장하지 않은 바뀜이 있어 겹친 줄은 셈할 수 없다.
    public var isUnsaved: Bool

    public init?(_ json: JSON) {
        guard case .array = json["files"] else { return nil }
        files = json["files"].list.compactMap { f in
            guard let path = f["path"].text else { return nil }
            let spots = f["spots"].list.map { Spot(line: $0["line"].int ?? 0, origin: Self.lines($0["origin"]), job: Self.lines($0["job"])) }
            return File(site: f["site"].text, path: path, spots: spots)
        }
        line = json["line"].line
        isUnsaved = json["code"].text == "dirty"
    }

    /// 빈 줄도 한 줄이다.
    private static func lines(_ json: JSON) -> [String] { json.list.map { if case .string(let s) = $0 { s } else { "" } } }
}

/// 이 일이 고친 가지와 그 안의 커밋.
public struct Commits: Readable, Identifiable {
    public struct Commit: Sendable, Equatable, Identifiable {
        public var id: String
        public var title: String
        public var who: String?
        public var at: Date?
    }

    public var site: String
    public var branch: String?
    public var base: String?
    /// 바꿔 고를 수 있는 합칠 가지.
    public var bases: [String]
    public var isOpen: Bool
    public var commits: [Commit]
    public var id: String { "\(site):\(branch ?? "")" }

    public init?(_ json: JSON) {
        guard let site = json["name"].text else { return nil }
        self.site = site
        branch = json["branch"].text
        base = json["base"].text
        bases = json["bases"].list.compactMap(\.text)
        isOpen = json["open"].on
        commits = json["commits"].list.compactMap { c in
            c["sha"].text.map { Commit(id: $0, title: c["title"].line ?? $0, who: c["who"].text, at: c["at"].date) }
        }
    }
}

// MARK: - GitHub

/// PR 에 달린 말 하나.
public struct Remark: Readable, Identifiable {
    public enum Kind: String, Sendable { case comment, review, line }

    public let id: String
    public var kind: Kind
    public var who: String
    public var text: String
    public var at: Date?
    public var path: String?
    public var line: Int?
    /// 그 줄의 둘레. git 이 적는 꼴 그대로다.
    public var hunk: String?
    /// 검토의 끝맺음(approved, changes_requested, commented).
    public var verdict: String?
    /// 줄에 단 말의 번호. 여기에 답할 수 있다.
    public var number: Int?
    /// 어느 말에 한 답인가.
    public var parent: Int?
    /// 이미 반영하게 했다.
    public var isTaken: Bool

    public init?(_ json: JSON) {
        guard let kind = json["kind"].text.flatMap(Kind.init) else { return nil }
        let text = json["body"].text ?? "", id = json["id"].text ?? ""
        verdict = json["state"].text
        guard !text.isEmpty || verdict == "approved" || verdict == "changes_requested" else { return nil }
        self.kind = kind
        self.text = text
        self.id = id.isEmpty ? "\(kind.rawValue):\(json["at"].text ?? text)" : id
        who = json["who"].text ?? ""
        at = json["at"].text.flatMap { try? Date($0, strategy: .iso8601) }
        path = json["path"].text
        line = json["line"].int
        hunk = json["hunk"].text
        number = kind == .line && id.hasPrefix("line:") ? Int(id.dropFirst(5)) : nil
        parent = json["reply_to"].int
        isTaken = json["taken"].double != nil
    }
}

/// 올리기 앞에 보여 주는 제목과 설명, 갈 곳.
public struct PullDraft: Readable {
    public struct Place: Sendable, Equatable, Identifiable {
        public var name: String
        public var repo: String?
        /// 내 저장소가 남의 것을 옮겨 온 것이면 그 원본.
        public var parent: String?
        public var branch: String?
        public var base: String?
        public var commits: Int
        public var id: String { name }
    }

    public var title: String
    public var text: String
    public var places: [Place]
    /// 올리면 남에게 보이는 것(커밋에 적힌 이름과 메일)을 알리는 말.
    public var notice: String?

    public init?(_ json: JSON) {
        guard let title = json["title"].text else { return nil }
        self.title = title
        text = json["body"].text ?? ""
        notice = json["mail"].line
        places = json["sites"].list.compactMap { s in
            s["name"].text.map {
                Place(name: $0, repo: s["repo"].text, parent: s["parent"].text, branch: s["branch"].text, base: s["base"].text, commits: s["commits"].int ?? 0)
            }
        }
    }
}

/// 실패한 검사의 까닭 한 줄.
public struct PullWhy: Readable, Identifiable {
    public let id: Int
    public var text: String

    public init?(_ json: JSON) {
        guard let id = json["number"].int, let text = json["why"].line else { return nil }
        (self.id, self.text) = (id, text)
    }
}

/// 합치기의 답. 물을 것이 있으면 아직 하지 않았다.
public struct PullAnswer: Readable {
    public var ask: String?
    public var line: String?

    public init?(_ json: JSON) {
        ask = json["ask"].line
        line = json["say"].line
    }
}

/// 컴퓨터가 아는 GitHub 저장소.
public struct Repo: Sendable, Equatable, Identifiable {
    public var id: String
    public var folder: String?
}

/// 로그인할 때 넣을 코드.
public struct LoginCode: Readable {
    public var code: String
    public var url: URL

    public init?(_ json: JSON) {
        guard let code = json["code"].text, let url = json["url"].text.flatMap(Web.init)?.url else { return nil }
        (self.code, self.url) = (code, url)
    }
}

/// 맡길 때 고르는 이슈나 PR.
public struct Issue: Readable, Identifiable {
    public var url: String
    public var repo: String
    public var number: Int
    public var title: String
    public var isPull: Bool
    /// 나에게 맡겨졌거나 내가 봐 줄 것.
    public var isMine: Bool
    public var id: String { url }

    public init?(_ json: JSON) {
        guard let url = json["url"].text, let number = json["number"].int else { return nil }
        self.url = url
        self.number = number
        repo = json["repo"].text ?? ""
        title = json["title"].line ?? url
        isPull = json["pr"].on
        isMine = json["tags"].list.contains { ["assigned", "review"].contains($0.text) }
    }
}
