import Foundation

/// AI 나 이어 둔 것이 보낸 소식.
public struct News: Readable, Identifiable {
    public enum Kind: String, Sendable { case info, report, alert, ask, say, reply }

    /// 소식이 놓이는 자리.
    public enum Place: String, Sendable { case mine = "me", news, log, none }

    public struct Old: Sendable, Equatable, Identifiable {
        public let id: Int
        public var text: String
        public var at: Date?
    }

    public let id: Int
    public var kind: Kind
    public var place: Place
    public var agent: String?
    public var who: String?
    public var text: String
    public var at: Date?
    public var options: [String]
    public var isWaiting: Bool
    public var isUnread: Bool
    public var isMine: Bool
    public var isQuiet: Bool
    /// 작을수록 급하다. 다섯은 적어 두기만 하는 것.
    public var level: Int
    public var card: Card?
    /// 같은 소식을 접은 수와 그 앞의 것들.
    public var count: Int
    public var older: [Old]

    public init?(_ json: JSON) {
        guard let id = json["id"].tail else { return nil }
        self.id = id
        kind = json["kind"].text.flatMap(Kind.init) ?? .info
        place = json["place"].text.flatMap(Place.init) ?? .news
        agent = json["agent"].text
        who = json["who"].line ?? json["label"].line
        text = json["text"].text.flatMap(Plain.text) ?? json["title"].line ?? ""
        at = json["at"].double.flatMap { $0 > 1e8 ? Date(timeIntervalSince1970: $0) : nil } ?? Date(day: json["day"].text, time: json["at"].text)
        options = json["options"].list.compactMap { $0.line ?? $0["label"].line }
        isWaiting = json["waiting"].on || json["status"].text == "waiting"
        isUnread = json["unread"].on
        isMine = json["from"].text == "me"
        isQuiet = json["quiet"].on
        level = json["level"].int ?? 4
        card = json["card"].one()
        count = json["n"].int ?? 1
        older = json["kids"].list.compactMap { kid in
            guard let id = kid["id"].tail, let text = kid["text"].line else { return nil }
            return Old(id: id, text: text, at: Date(day: kid["day"].text, time: kid["at"].text))
        }
        guard !text.isEmpty || card != nil else { return nil }
    }
}

/// 소식에 든 작은 카드: 큰 숫자, 줄, 막대, 나눈 묶음.
public struct Card: Readable {
    public enum Tone: String, Sendable {
        case good, warn, bad, calm

        init(_ json: JSON) { self = json["tone"].text.flatMap(Self.init(rawValue:)) ?? .calm }
    }

    public struct Stat: Sendable, Equatable, Identifiable {
        public var value: String
        public var unit: String?
        public var label: String?
        public var id: String { "\(label ?? "")|\(value)" }
    }

    public struct Row: Sendable, Equatable, Identifiable {
        public var id: Int
        public var time: String?
        public var title: String
        public var sub: String?
        public var value: String?
        public var tag: String?
        public var tone: Tone
    }

    public struct Meter: Sendable, Equatable {
        public var share: Double
        public var label: String?
        public var note: String?
        public var tone: Tone
    }

    public struct Part: Sendable, Equatable, Identifiable {
        public var id: Int
        public var title: String?
        public var sub: String?
        public var lines: [String]
        public var rows: [Row]
    }

    /// 자세히 볼 수 있는 자리.
    public struct Door: Sendable, Equatable {
        public var label: String
        public var page: Media
    }

    public var title: String?
    public var sub: String?
    public var tone: Tone
    public var big: Stat?
    public var stats: [Stat]
    public var rows: [Row]
    public var meter: Meter?
    public var parts: [Part]
    public var note: String?
    public var door: Door?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        title = json["title"].line
        sub = json["sub"].line
        tone = Tone(json)
        note = json["note"].text.flatMap(Plain.text)
        door = Media(json["open"]["path"].text).map { Door(label: json["open"]["label"].line ?? say("자세히"), page: $0) }
        big = Self.stat(json["big"])
        stats = json["stats"].list.compactMap(Self.stat)
        rows = Self.rows(json["rows"])
        let m = json["meter"]
        meter = m["value"].double.map { Meter(share: min(1, max(0, $0 > 1 ? $0 / 100 : $0)), label: m["label"].line, note: m["note"].line, tone: Tone(m)) }
        parts = json["sections"].list.enumerated().compactMap { i, p in
            let (lines, rows) = (p["lines"].list.compactMap(\.line), Self.rows(p["rows"]))
            return lines.isEmpty && rows.isEmpty ? nil : Part(id: i, title: p["title"].line, sub: p["sub"].line, lines: lines, rows: rows)
        }
        guard title != nil || big != nil || !rows.isEmpty || !stats.isEmpty || !parts.isEmpty || meter != nil || note != nil else { return nil }
    }

    private static func stat(_ json: JSON) -> Stat? {
        json["value"].text.map { Stat(value: $0, unit: json["unit"].line, label: json["label"].line) }
    }

    private static func rows(_ json: JSON) -> [Row] {
        json.list.enumerated().compactMap { i, r in
            guard let title = r["title"].line ?? r["text"].line ?? r.line else { return nil }
            let span = [r["time"].text, r["end"].text].compactMap(\.self).joined(separator: "–")
            return Row(
                id: i, time: span.isEmpty ? nil : span, title: title, sub: r["sub"].line ?? r["note"].line, value: r["value"].text,
                tag: r["tag"].line, tone: Tone(r))
        }
    }
}

/// 내가 할 일이나 확인할 것.
public struct Todo: Readable, Identifiable {
    public let id: Int
    public var title: String
    public var note: String?
    public var from: String?
    public var isDone: Bool
    public var isCheck: Bool
    /// 시안 가운데 하나를 고르는 것. 내 차례의 카드에서 고른다.
    public var isDraft: Bool
    public var at: Date?
    public var due: String?
    public var job: Int?

    public init?(_ json: JSON) {
        guard let id = json["id"].tail, let title = json["title"].line else { return nil }
        self.id = id
        self.title = title
        note = json["note"].line
        from = json["from"].line
        isDone = json["done"].on
        isCheck = (json["kind"].text ?? "check") == "check"
        isDraft = json["drafts"].on
        at = Date(day: json["day"].text, time: json["at"].text)
        due = json["due"].line
        job = json["job"].ref
    }
}

/// 소식을 보내오는 쪽.
public struct Agent: Readable, Identifiable {
    public let id: String
    public var name: String
    public var unread: Int
    public var isOnline: Bool
    public var isTyping: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["label"].line ?? id
        unread = json["unread"].int ?? 0
        isOnline = json["online"].on
        isTyping = json["typing"].on
    }
}

/// 달력의 하루.
public struct Day: Readable, Identifiable {
    public struct Event: Sendable, Equatable, Identifiable {
        public var id: String
        public var title: String
        public var time: String?
        public var from: String?
        /// plop 이 하기로 한 일이면 그 자동화의 번호.
        public var booking: Int?
        public var isLive: Bool
    }

    /// "2026-12-23"
    public let id: String
    public var date: Date?
    public var events: [Event]

    public init?(_ json: JSON) {
        guard let day = json["day"].text else { return nil }
        id = day
        date = Date(said: day)
        events = json["agents"].list.enumerated().flatMap { a, agent in
            agent["events"].list.enumerated().compactMap { i, e in
                e["title"].line.map {
                    Event(id: "\(day).\(a).\(i)", title: $0, time: e["time"].text, from: agent["label"].line, booking: e["sched"].ref, isLive: e["live"].on)
                }
            }
        }
        .sorted { ($0.time ?? "") < ($1.time ?? "") }
    }
}
