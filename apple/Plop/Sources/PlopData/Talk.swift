import Foundation

/// 홈의 말 하나.
public struct Talk: Readable, Identifiable {
    public enum Kind: Sendable, Hashable {
        /// 내가 한 말.
        case me
        /// plop 의 답.
        case plop
        /// 내 말이 어느 스레드로 갔는지. 말이 아니라 줄로 보인다.
        case route
        /// 스레드에 이어 붙였다.
        case join
        /// 다른 곳에서 온 소식.
        case news
        /// 확인할 것이 생겼다.
        case check
    }

    /// 이 말이 낳은 것으로 가는 길.
    public enum Link: Sendable, Hashable {
        case jobs([Int])
        case thread(Int, title: String?)
        case memo(Int)
        case addon(plan: Int)
        case web(URL)
    }

    /// 말이 간 스레드의 지금.
    public struct Place: Sendable, Hashable {
        public var id: Int
        public var title: String
        public var project: String?
        public var mark: Mark
        public var now: String?
        public var result: String?
        /// 몇 걸음 가운데 몇 번째.
        public var step: Int?
        public var steps: Int?
    }

    public let id: Int
    public var kind: Kind
    public var text: String
    /// 내가 답하려고 가리킨 말.
    public var quote: String?
    /// 내 말이 간 프로젝트의 이름.
    public var topic: String?
    public var at: Date?
    public var worker: Worker?
    public var why: String?
    /// 답이 다 왔다. 아니면 아직 쓰는 중.
    public var isDone: Bool
    public var hasFailed: Bool
    public var attached: String?
    public var media: [Show]
    public var links: [Link]
    public var place: Place?
    /// 말 전체가 그대로 일이 되었다. 답이 아니라 맡긴 자리로 보인다.
    public var isHanded: Bool
    /// 기다리는 말(지금 하는 답이 끝나면 보낸다).
    public var isHeld: Bool
    /// 소식을 보낸 쪽의 말.
    public var message: Int?
    public var agent: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        let extra = json["extra"]
        kind = Self.kind(json)
        // 내가 쓴 말은 다듬지 않고, 보낼 때 함께 적힌 인용과 프로젝트만 떼어 둔다
        let said = json["text"].text ?? ""
        if json["role"].text == "me" {
            let mine = Item.Said.parts(said)
            quote = mine.0
            (text, topic) = Self.topic(mine.1)
        } else {
            text = extra["ack"]["text"].line ?? extra["say"].line ?? said
        }
        at = Date(day: json["day"].text, time: json["at"].text)
        worker = Worker(json)
        why = json["why"].line
        isDone = json["done"].bool ?? true
        hasFailed = json["failed"].on
        attached = json["att"].text
        media = Self.media(json)
        links = Self.links(extra)
        place = Self.place(json)
        isHanded = json["line"].ref == nil && !(extra["trace"]["jobs"].list + extra["moved"]["jobs"].list).isEmpty
        isHeld = extra["held"].on
        message = json["msg"].tail
        agent = json["agent"].text
    }

    /// 아직 한 글자도 오지 않은 답. 이때만 점 세 개를 보인다.
    public var isThinking: Bool { kind == .plop && !isDone && text.isEmpty }

    /// 글 끝의 "(프로젝트: 이름)".
    private static func topic(_ text: String) -> (String, String?) {
        guard text.hasSuffix(")"), let found = text.firstMatch(of: /\s*\(프로젝트:\s*([^)]+)\)$/) else { return (text, nil) }
        return (String(text[..<found.range.lowerBound]), String(found.1))
    }

    private static func kind(_ json: JSON) -> Kind {
        switch json["kind"].text {
        case "route": .route
        case "join": .join
        case "news": .news
        case "mine": .check
        default: json["role"].text == "me" ? .me : json["extra"]["trace"].on ? .route : .plop
        }
    }

    private static func media(_ json: JSON) -> [Show] {
        let whole: [Show] = json["media"].all()
        if !whole.isEmpty { return whole }
        let pics = json["pics"].texts.compactMap { Show(["kind": "image", "url": .string($0)]) }
        return pics + json["videos"].list.compactMap { Show(["kind": "video", "url": $0["url"], "thumb": $0["frames"][0]]) }
    }

    private static func links(_ extra: JSON) -> [Link] {
        var out: [Link] = []
        let jobs = (extra["trace"]["jobs"].list + extra["then"]["jobs"].list + extra["moved"]["jobs"].list).compactMap(\.ref)
        if !jobs.isEmpty { out.append(.jobs(jobs)) }
        if let memo = extra["memo"].ref ?? extra["link_memo"].ref { out.append(.memo(memo)) }
        if let plan = extra["addon_plan"].ref { out.append(.addon(plan: plan)) }
        if let thread = extra["relocated"]["thread"].ref { out.append(.thread(thread, title: extra["relocated"]["title"].line)) }
        return out
    }

    private static func place(_ json: JSON) -> Place? {
        let (line, thread) = (json["line"], json["thread"])
        guard let id = line.ref ?? thread.ref else { return nil }
        return Place(
            id: id,
            title: line["title"].line ?? thread["title"].line ?? say("스레드"),
            project: line["project"].text ?? thread["project"].text,
            mark: Mark(phase: line["phase"].text),
            now: line["now"].line ?? line["step_t"].line,
            result: line["result"].line,
            step: line["step_i"].int,
            steps: line["step_n"].int
        )
    }
}

/// 말을 어디로 보냈는지 정해지는 순간의 소식.
public struct Route: Readable {
    public enum To: String, Sendable {
        /// 말로 답한다.
        case talk
        /// 말로 답하지 않고 일로 시작했다.
        case work = "task"
        /// 답도 하고 일도 한다.
        case both = "mixed"
        /// 아직 정하는 중.
        case pending
        case other
    }

    public var to: To
    /// 답할 자리.
    public var reply: Int?
    public var jobs: [Int]

    public init?(_ json: JSON) {
        guard let to = json["to"].text else { return nil }
        self.to = To(rawValue: to) ?? .other
        reply = json["reply_id"].int
        jobs = json["jobs"].list.compactMap(\.ref)
    }
}

/// 말이 간 곳을 대화에서 일로, 일에서 대화로 바꾼 뒤.
public struct Turned: Readable {
    /// 대화가 됐으면 답할 자리.
    public var reply: Int?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        reply = json["talk"]["reply_id"].int
    }
}

/// 흘러오는 답. 글은 처음부터 지금까지 전부다.
public struct Stream: Readable {
    public let id: Int
    public var text: String
    public var isDone: Bool
    public var hasFailed: Bool
    public var thread: Int?

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        text = json["text"].text ?? ""
        isDone = json["done"].on
        hasFailed = json["failed"].on
        thread = json["thread"].ref
    }
}

/// 최근 말보다 앞의 것 한 묶음. 오래된 것부터 온다.
public struct OlderTalk: Readable {
    public var list: [Talk]
    /// 앞에 더 있다.
    public var hasMore: Bool

    public init?(_ json: JSON) {
        guard case .array = json["talk"] else { return nil }
        list = json["talk"].all()
        hasMore = json["more"].bool ?? false
    }
}

extension API {
    /// 이 말보다 앞의 말 예순 개.
    public static func talk(before id: Int) -> Query<OlderTalk> { Query(get("/talk", ["before": "\(id)"])) }

    /// 일로 맡긴 말에 말로 답하게.
    public static func answer(job: Int) -> Query<Turned> { Query(post("/reroute", ["job": .int(job), "to": "talk"])) }
    /// 말로 답한 말을 일로 하게.
    public static func work(talk: Int) -> Query<Turned> { Query(post("/reroute", ["talk": .int(talk), "to": "task"])) }
    /// 자주 쓰는 말로 담는다. 글을 쓰다 / 를 치면 나온다.
    public static func keep(phrase: String, project: String?) -> Call { post("/snippets", ["text": .string(phrase), "project": JSON(project)]) }
}
