import Foundation

/// 일 하나가 바꾼 것 전부.
public struct Changes: Readable {
    public var files: [Change]
    /// 사이트마다의 바뀐 줄(git 이 적는 꼴 그대로).
    public var patches: [String]
    /// 너무 커서 뒤를 잘랐다.
    public var isCut: Bool
    /// 파일이나 덩이만 되돌려 둔 것.
    public var taken: [Taken]
    /// 무엇이 바뀌었는지 쉬운 말로 몇 줄. 아직 적지 않았으면 nil.
    public var line: String?
    /// 본체의 답 그대로. 바뀐 줄을 그리는 `PlopText.Patch` 만 읽는다.
    public let served: JSON

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        served = json
        taken = json["taken"].all()
        line = json["text"].text
        files = json["files"].all()
        patches = json["sites"].list.compactMap { $0["patch"].text }
        isCut = json["sites"].list.contains { $0["cut"].on }
    }
}

public struct Change: Readable, Identifiable {
    public enum Kind: String, Sendable { case text, code, image, table, binary }

    public var site: String?
    public var path: String
    public var kind: Kind
    public var added: Int
    public var removed: Int
    /// 무엇이 바뀌었는지 쉬운 말로.
    public var line: String?
    public var isTest: Bool
    /// 사람이 읽지 않는 파일(기계가 만든 것).
    public var isMade: Bool
    public var id: String { "\(site ?? ""):\(path)" }

    public init?(_ json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.path = path
        site = json["site"].text
        kind = json["kind"].text.flatMap(Kind.init) ?? (json["binary"].on ? .binary : .text)
        added = json["add"].int ?? 0
        removed = json["del"].int ?? 0
        isTest = json["test"].on
        isMade = json["gen"].on
        line = json["say"].line
    }

    public var name: String { path.split(separator: "/").last.map(String.init) ?? path }
}

/// 따로 둔 자리에서 고친 것이 어디까지 갔나.
public struct Branch: Readable, Identifiable {
    public var site: String
    public var name: String?
    public var base: String?
    public var state: String?
    public var why: String?
    public var isReverted: Bool
    public var id: String { "\(site):\(name ?? "")" }

    public init?(_ json: JSON) {
        guard let site = json["name"].text else { return nil }
        self.site = site
        name = json["branch"].text
        base = json["base_branch"].text
        state = json["state"].text
        why = json["why"].line
        isReverted = json["reverted"].on
    }
}

/// GitHub 에 올린 요청.
public struct Pull: Readable, Identifiable {
    public enum State: String, Sendable { case open, merged, closed, draft }
    public enum Checks: String, Sendable { case pass, fail, running, none }
    public enum Verdict: String, Sendable { case approved, changes, commented, none }
    public struct Check: Sendable, Equatable, Identifiable {
        public enum State: String, Sendable { case pass, fail, running, skip }
        public var name: String
        public var state: State
        public var url: URL?
        public var id: String { name }
    }
    /// 되돌리려고 만든 PR.
    public struct Back: Sendable, Equatable {
        public var number: Int
        public var isMerged: Bool
    }

    public let id: Int
    public var url: URL?
    public var site: String?
    public var title: String?
    public var state: State
    public var checks: Checks
    public var review: Verdict
    public var canMerge: Bool
    public var repo: String?
    public var branch: String?
    public var base: String?
    /// 설명.
    public var text: String?
    /// "검사 3개 통과 · 댓글 1개"
    public var line: String?
    public var jobs: [Check]
    /// 올린 뒤에 더 고친 것이 있다.
    public var isBehind: Bool
    /// 통과하면 합치기, 실패하면 고치기.
    public var merges: Bool
    public var fixes: Bool
    public var back: Back?

    public init?(_ json: JSON) {
        guard let number = json["number"].int else { return nil }
        id = number
        repo = json["repo"].text
        branch = json["branch"].text
        base = json["base"].text
        text = json["body"].text
        line = json["say"].line
        jobs = json["jobs"].list.compactMap { c in
            c["name"].text.map { Check(name: $0, state: c["state"].text.flatMap(Check.State.init) ?? .running, url: c["url"].text.flatMap(Web.init)?.url) }
        }
        isBehind = json["behind"].on
        merges = json["auto"]["merge"].on
        fixes = json["auto"]["fix"].on
        back = json["back"]["number"].int.map { Back(number: $0, isMerged: json["back"]["merged"].on) }
        url = json["url"].text.flatMap(Web.init)?.url
        site = json["site"].text
        title = json["title"].line
        state = json["state"].text.flatMap(State.init) ?? .open
        checks = json["checks"].text.flatMap(Checks.init) ?? .none
        review = json["review"].text.flatMap(Verdict.init) ?? .none
        canMerge = json["mergeable"].on
    }
}

/// GitHub 와 이어져 있나.
public struct GitHub: Readable {
    public enum State: String, Sendable { case ready, login, install }
    public var state: State
    public var user: String?
    public var line: String?
    public var repos: [Repo]

    public init?(_ json: JSON) {
        guard let state = json["state"].text.flatMap(State.init) else { return nil }
        self.state = state
        repos = json["repos"].list.compactMap { r in r["repo"].text.map { Repo(id: $0, folder: r["name"].text) } }
        user = json["user"].text
        line = json["say"].line
    }
}

/// 폴더 하나를 펼친 것.
public struct Folder: Readable {
    public struct Entry: Sendable, Equatable, Identifiable {
        public var name: String
        public var isFolder: Bool
        public var size: Int
        public var changed: Date?
        public var isLocked: Bool
        public var id: String { name }
    }

    public var root: String?
    public var path: String
    public var entries: [Entry]
    /// 다 보내지 못하고 남은 수.
    public var more: Int

    public init?(_ json: JSON) {
        guard case .array = json["items"] else { return nil }
        root = json["root"].text
        path = json["path"].text ?? ""
        entries = json["items"].list.compactMap { i in
            i["name"].text.map {
                Entry(name: $0, isFolder: i["dir"].on, size: i["size"].int ?? 0, changed: i["mtime"].date, isLocked: i["locked"].on)
            }
        }
        more = json["more"].int ?? 0
    }
}

/// 글 파일 하나.
public struct Page: Readable {
    public var path: String
    public var text: String
    public var kind: String?
    /// 읽은 뒤에 다른 데서 고쳤는지 알아보는 표.
    public var tag: String?
    public var size: Int

    public init?(_ json: JSON) {
        guard let path = json["path"].text else { return nil }
        self.path = path
        if case .string(let s) = json["text"] { text = s } else { text = "" }
        kind = json["kind"].text
        tag = json["etag"].text
        size = json["size"].int ?? text.utf8.count
    }
}

/// 찾은 것 하나.
public struct Found: Sendable, Equatable, Identifiable {
    public enum Kind: String, Sendable, CaseIterable { case file, photo, plop, talk, note }

    public var id: String
    public var kind: Kind
    public var title: String
    public var line: String?
    public var at: Date?
    public var media: Media?
    public var thumb: Media?
    public var thread: Int?
    public var job: Int?
    public var memo: Int?
    /// 나눈 말의 번호. 그 말이 있는 데로 내려가서 연다.
    public var talk: Int?
    /// 크게 볼 수 있는 파일.
    public var show: Show?
    /// 끝난 일이나 그 결과이면 어느 프로젝트의 것이고 누가 했는지.
    public var project: String?
    public var worker: Worker?
    /// 메모이면 그 메모.
    public var note: Memo?

    /// 답은 찾은 곳마다 꼴이 달라서, 어디서 찾았는지를 함께 받는다.
    init?(_ json: JSON, in place: Kind) {
        guard let title = json["title"].line ?? json["name"].text ?? json["text"].line else { return nil }
        self.title = title
        kind = place
        line = json["title"].line == nil ? json["where"].line : json["text"].line ?? json["summary"].line ?? json["project"].text
        at = json["at"].date
        media = Media(json["url"].text)
        thumb = Media(json["thumb"].text)
        thread = json["thread"].ref
        let isMemo = json["kind"].text == "memo"
        job = json["job"].ref ?? (place == .plop ? json["id"].int : nil)
        memo = isMemo ? json["id"].int : nil
        talk = place == .talk ? json["id"].int : nil
        show = place == .file || place == .photo ? Show(json) : nil
        project = json["project"].text
        note = json["memo"].one()
        worker = place == .plop ? Worker(json) : nil
        id = "\(place.rawValue):\(isMemo ? "memo" : ""):\(json["id"].text ?? json["job"].text ?? media?.path ?? title)"
    }
}

/// 찾기의 답.
public struct Findings: Readable {
    public var items: [Found]
    public var line: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        let place = json["where"].text.flatMap(Found.Kind.init) ?? .file
        let found =
            json["items"].list.compactMap { Found($0, in: place) } + json["talk"].list.compactMap { Found($0, in: .talk) }
            + json["notes"].list.compactMap { Found($0, in: .note) }
        var seen = Set<String>()
        items = found.filter { seen.insert($0.id).inserted }
        line = json["say"].line
    }
}

/// 열어 둔 터미널.
public struct Terminal: Readable, Identifiable {
    public let id: String
    public var title: String
    public var folder: String?
    /// 어디의 터미널인가("project:이름", "site:12"). 같은 자리의 것끼리 탭으로 묶는다.
    public var place: String
    public var isAlive: Bool
    public var exit: Int?
    public var ai: AI?
    public var started: Date?

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        title = json["title"].text ?? json["shell"].text ?? say("터미널")
        folder = json["cwd"].text ?? json["where"].text
        place = json["where"].text ?? ""
        isAlive = json["alive"].bool ?? true
        exit = json["exit"].int
        ai = json["ai"].text.flatMap { AI(engine: $0) }
        started = json["started"].date
    }
}

/// 터미널이 뱉은 것. `next` 부터 다시 묻는다.
public struct Output: Readable {
    public var data: String
    public var next: Int
    public var isAlive: Bool
    /// 아직 남아 있는 첫 자리. 물은 자리보다 뒤면 그 사이의 글은 이미 버려졌다.
    public var base: Int
    /// 이 글이 적힌 때의 칸과 줄 수. 다른 크기로 읽으면 줄이 어긋난다.
    public var size: Size?
    /// 지금까지 나온 것을 다 받았나.
    public var isLast: Bool
    /// 끝난 값. 아직 돌고 있으면 nil.
    public var exit: Int?

    public struct Size: Hashable, Sendable {
        public var columns: Int
        public var rows: Int

        public init(columns: Int, rows: Int) { (self.columns, self.rows) = (columns, rows) }
    }

    public init?(_ json: JSON) {
        guard let next = json["next"].int else { return nil }
        if let columns = json["cols"].int, let rows = json["rows"].int { size = Size(columns: columns, rows: rows) }
        isLast = json["end"].int.map { next >= $0 } ?? true
        self.next = next
        if case .string(let s) = json["data"] { data = s } else { data = "" }
        isAlive = json["alive"].bool ?? true
        exit = json["exit"].int
        base = json["base"].int ?? 0
    }
}
