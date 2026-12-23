import Foundation

/// 담아 둔 링크나 글 하나.
public struct Memo: Readable, Identifiable {
    public enum Kind: String, Sendable { case youtube, instagram, pinterest, web, note }

    public enum State: String, Sendable {
        /// 읽는 중.
        case reading
        /// 남겨 둔 것.
        case kept
        /// 만료되거나 볼 수 없게 된 것.
        case out
        case applied
        case folded
    }

    /// 이 메모로 할 만한 것.
    public struct Idea: Sendable, Equatable, Identifiable {
        public var id: Int
        public var place: String?
        public var text: String
        public var why: String?
    }

    public struct Attached: Sendable, Equatable, Identifiable {
        public var id: Int
        public var name: String
        public var kind: Show.Kind
        public var media: Media?
    }

    /// 메모에 대해 주고받은 말.
    public struct Line: Sendable, Equatable, Identifiable {
        public var id: Int
        public var text: String
        public var isMine: Bool
        public var at: String?
    }

    /// 메모로 시작한 일.
    public struct Applied: Sendable, Equatable {
        public enum State: String, Sendable { case running, failed, done, gone }
        public var state: State
        public var text: String?
        public var summary: String?
        public var jobs: [Int]
    }

    public struct Reminder: Sendable, Equatable {
        public var text: String
        public var booking: Int?
    }

    public let id: Int
    public var kind: Kind
    public var state: State
    public var title: String
    /// 목록에 보이는 한 줄.
    public var line: String?
    public var gist: String?
    public var summary: String?
    public var source: String?
    public var url: URL?
    /// 어디에 쓰면 좋을지.
    public var place: String?
    public var why: String?
    public var tags: [String]
    public var ideas: [Idea]
    public var isPinned: Bool
    public var isArchived: Bool
    public var isFresh: Bool
    public var isFound: Bool
    public var created: Date?
    public var updated: Date?
    public var files: [Attached]
    public var lines: [Line]
    public var isAnswering: Bool
    public var isStuck: Bool
    public var question: String?
    public var reason: String?
    public var project: String?
    public var applied: Applied?
    public var reminder: Reminder?
    public var thread: Int?
    /// 내가 적은 글 그대로.
    public var note: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        kind = json["kind"].text.flatMap(Kind.init) ?? .web
        state = json["state"].text.flatMap(State.init) ?? .kept
        title = json["title"].line ?? json["raw_notes"].line ?? json["url"].text ?? say("메모")
        line = json["line"].line ?? json["gist"].line
        gist = json["gist"].line
        summary = json["summary"].text.flatMap(Plain.text)
        source = json["source"].line ?? json["kind_label"].line
        url = json["url"].text.flatMap(Web.init)?.url
        place = json["where"].line
        why = json["why"].line
        tags = json["tags"].texts
        ideas = json["proposals"].list.enumerated().compactMap { i, p in
            p["idea"].line.map { Idea(id: i, place: p["program"].line, text: $0, why: p["why"].line) }
        }
        isPinned = json["pinned"].on
        isArchived = json["archived"].on
        isFresh = json["fresh"].on
        isFound = json["origin"].text == "found"
        created = json["created"].date
        updated = json["updated"].date
        files = json["files"].list.enumerated().compactMap { i, f in
            f["name"].text.map {
                Attached(id: f["n"].int ?? i, name: $0, kind: f["kind"].text.flatMap(Show.Kind.init) ?? .file, media: Media(f["view"].text ?? f["url"].text))
            }
        }
        lines = json["talk"].list.enumerated().compactMap { i, t in
            guard let text = t["me"].text ?? t["re"].text else { return nil }
            return Line(id: i, text: text, isMine: t["me"].text != nil, at: t["at"].text)
        }
        isAnswering = json["talk_wait"].on
        isStuck = json["talk_stuck"].on
        question = json["ask"].line
        reason = json["reason"].line
        project = json["project"].text
        applied = Self.applied(json["applied"])
        reminder = json["remind"]["line"].line.map { Reminder(text: $0, booking: json["remind"]["sched"].ref) }
        thread = json["thread_id"].ref ?? json["thread"].ref
        note = json["raw_notes"].text
    }

    private static func applied(_ json: JSON) -> Applied? {
        guard let state = json["state"].text.flatMap(Applied.State.init) else { return nil }
        return Applied(state: state, text: json["line"].line, summary: json["summary"].line, jobs: json["jobs"].list.compactMap(\.ref))
    }
}

/// 메모 화면 하나.
public struct MemoPage: Readable {
    public struct Group: Sendable, Equatable, Identifiable {
        public var id: String
        public var title: String
        public var line: String?
        public var count: Int
    }

    public struct Counts: Sendable, Equatable {
        public var kept = 0
        public var applied = 0
        public var folded = 0
        public var reading = 0
        public var out = 0
        public var fresh = 0
    }

    public var items: [Memo]
    public var groups: [Group]
    public var counts: Counts
    public var places: [String]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        items = json["items"].all()
        groups = json["groups"].list.compactMap { g in
            guard let id = g["id"].text, let title = g["title"].line else { return nil }
            return Group(id: id, title: title, line: g["line"].line, count: g["n"].int ?? 0)
        }
        let seg = json["seg"]
        counts = Counts(
            kept: seg["kept"].int ?? 0, applied: seg["applied"].int ?? 0, folded: seg["folded"].int ?? 0, reading: seg["reading"].int ?? 0,
            out: seg["out"].int ?? json["out"].int ?? 0, fresh: seg["fresh"].int ?? 0)
        places = json["programs"].list.compactMap { $0.line ?? $0["name"].line ?? $0["label"].line }
    }
}

/// plop 이 먼저 꺼낸 생각 하나.
public struct Tip: Readable, Identifiable {
    public let id: Int
    public var title: String
    public var text: String?
    public var why: String?
    public var place: String?
    public var url: URL?
    public var isKept: Bool
    public var isHidden: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].int, let title = json["title"].line ?? json["line"].line ?? json["idea"].line else { return nil }
        self.id = id
        self.title = title
        text = json["text"].line ?? json["gist"].line ?? json["summary"].line
        why = json["why"].line
        place = json["program"].line ?? json["where"].line
        url = json["url"].text.flatMap(Web.init)?.url
        isKept = json["kept"].on || json["state"].text == "kept"
        isHidden = json["hidden"].on || json["state"].text == "hidden"
    }
}
