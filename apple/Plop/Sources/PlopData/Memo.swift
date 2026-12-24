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
        /// 붙인 것이 아니라 링크의 대표 그림.
        public var isCover: Bool
    }

    /// 메모에 대해 주고받은 말.
    public struct Line: Sendable, Equatable, Identifiable {
        public var id: Int
        public var text: String
        public var isMine: Bool
        public var at: Date?
    }

    /// 이 메모에 있었던 일 한 줄.
    public struct Entry: Sendable, Equatable, Identifiable {
        public var id: Int
        public var text: String
        public var at: Date?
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
    /// 내가 몸소 할 일. plop 이 대신할 수 없어 알려 주기만 한다.
    public var isMine: Bool
    /// 함께 볼 메모들의 묶음(`MemoPage.Group`).
    public var group: String?
    public var created: Date?
    public var updated: Date?
    public var files: [Attached]
    public var lines: [Line]
    public var log: [Entry]
    /// 담을 때 함께 적은 말.
    public var said: String?
    /// 해 본다면 할 첫걸음과 그 단추의 이름, 드는 품, 아직 못 하는 까닭.
    public var step: String?
    public var act: String?
    public var cost: String?
    public var block: String?
    public var isAnswering: Bool
    public var isStuck: Bool
    public var question: String?
    public var reason: String?
    public var project: String?
    public var applied: Applied?
    public var reminder: Reminder?
    public var thread: Int?
    public var threadName: String?
    /// 내가 적은 글 그대로.
    public var note: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        kind = json["kind"].text.flatMap(Kind.init) ?? .web
        state = json["state"].text.flatMap(State.init) ?? .kept
        let site = json["url"].text.flatMap(Web.init)?.url.host().map { $0.hasPrefix("www.") ? String($0.dropFirst(4)) : $0 }
        title = json["title"].line ?? site ?? json["say"].line.map { String($0.prefix(40)) } ?? json["raw_notes"].line ?? say("메모")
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
        isMine = json["who"].text == "mine"
        group = json["group"].text
        created = json["created"].date
        updated = json["updated"].date
        files = json["files"].list.enumerated().compactMap(Self.file)
        lines = json["talk"].list.enumerated().flatMap(Self.lines)
        log = json["log"].list.enumerated().compactMap { i, l in l["text"].line.map { Entry(id: i, text: $0, at: l["at"].date) } }
        said = json["say"].text
        step = json["step"].line
        // 적용할 것이 없으면 본체가 "keep" 이라고만 적는다
        act = json["act"].line.flatMap { $0 == "keep" ? nil : $0 }
        cost = json["cost"].line
        block = json["block"].line
        isAnswering = json["talk_wait"].on
        isStuck = json["talk_stuck"].on
        question = json["ask"].line
        reason = json["reason"].line
        project = json["project"].text ?? json["program"].text
        applied = Self.applied(json["applied"])
        reminder = json["remind"]["line"].line.map { Reminder(text: $0, booking: json["remind"]["sched"].ref) }
        thread = json["thread_id"].ref ?? json["thread"].ref
        threadName = json["thread"].line
        note = json["raw_notes"].text
    }

    private static func file(_ i: Int, _ json: JSON) -> Attached? {
        // `kind` 는 "사진" 같은 이름표고, 무엇으로 열지는 `view` 가 안다
        let kind = json["view"].text.flatMap { $0 == "text" ? .doc : Show.Kind(rawValue: $0) } ?? .file
        return json["name"].text.map { Attached(id: json["n"].int ?? i, name: $0, kind: kind, media: Media(json["url"].text), isCover: json["cover"].on) }
    }

    /// 내 말과 그 답이 한 칸에 함께 온다. 답은 아직 없을 수 있다.
    private static func lines(_ i: Int, _ json: JSON) -> [Line] {
        let at = json["at"].date
        let mine = json["me"].text.map { Line(id: i * 2, text: $0, isMine: true, at: at) }
        let reply = json["re"].text.map { Line(id: i * 2 + 1, text: $0, isMine: false, at: at) }
        return [mine, reply].compactMap(\.self)
    }

    static func applied(_ json: JSON) -> Applied? {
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

        public init(id: String, title: String, line: String? = nil, count: Int) {
            (self.id, self.title, self.line, self.count) = (id, title, line, count)
        }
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
    public var why: String?
    public var source: String?
    public var topic: String?
    public var url: URL?
    /// 글, 영상, 도구 같은 갈래.
    public var kind: String?
    /// 해 본다면 할 한 가지.
    public var step: String?
    public var isSeen: Bool
    public var at: Date?
    /// 이것으로 시작한 일.
    public var applied: Memo.Applied?

    public init?(_ json: JSON) {
        guard let id = json["id"].int, let title = json["title"].line else { return nil }
        self.id = id
        self.title = title
        why = json["why"].line
        source = json["source"].line
        topic = json["topic"].line
        url = json["url"].text.flatMap(Web.init)?.url
        kind = json["kind"].line
        step = json["apply"].line
        isSeen = json["seen"].on
        at = json["at"].date
        applied = Memo.applied(json["applied"])
    }
}
