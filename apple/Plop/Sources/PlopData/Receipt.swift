import Foundation

/// 방에서 나눠 맡길 스레드 하나. 이름은 있는 스레드를 가리키는 데 쓰지 않는다.
public struct Aim: Sendable, Hashable, Codable, Identifiable {
    public let id: UUID
    /// 있는 스레드. 없으면 `title` 로 새로 연다.
    public var thread: Int?
    public var title: String
    /// 이 스레드에만 하는 말.
    public var words: String
    /// 고르지 않으면 함께 고른 AI.
    public var engine: String?

    public init(thread: Int? = nil, title: String = "", words: String = "", engine: String? = nil) {
        id = UUID()
        self.thread = thread
        self.title = title
        self.words = words
        self.engine = engine
    }

    /// 본체가 받는 크기.
    public static let longestName = 40, longestWords = 8000

    public var name: String { title.trimmingCharacters(in: .whitespacesAndNewlines) }
    /// 제 할 말이 따로 있어 함께 할 말이 없어도 된다.
    public var isFull: Bool { !words.allSatisfy(\.isWhitespace) }

    /// 이대로는 맡길 수 없는 까닭.
    public var fault: String? {
        if thread == nil {
            if name.isEmpty { return say("새 스레드 이름 필요") }
            if name.unicodeScalars.count > Self.longestName || name.contains(where: \.isNewline) { return say("스레드 이름은 한 줄, 40자 이내") }
        }
        return words.unicodeScalars.count > Self.longestWords ? say("개별 요청은 8,000자 이내") : nil
    }

    var body: JSON {
        var out: [String: JSON] = ["instruction": .string(words)]
        if let thread { out["id"] = .int(thread) } else { out["title"] = .string(name) }
        if let engine { out["engine"] = .string(engine) }
        return .object(out)
    }
}

/// 방에서 골라 맡긴 요청 하나와, 스레드마다의 지금.
public struct Receipt: Readable, Identifiable {
    public struct Part: Sendable, Equatable, Identifiable {
        public enum State: Sendable { case working, waiting, over, stopped, canceled }

        /// 일의 번호.
        public let id: Int
        public var thread: Int?
        public var title: String
        public var request: String
        public var engine: AI?
        public var state: State
        /// 나온 결과. 아직이면 비어 있다.
        public var text: String
    }

    public let id: Int
    public var parts: [Part]
    /// 그때 고른 폴더와 권한.
    public var folder: String?
    public var refs: [String]
    public var level: String?

    public init?(_ json: JSON) {
        guard let id = json["entry"].ref else { return nil }
        self.id = id
        parts = json["results"].list.compactMap(Part.init)
        let context = json["requestContext"]
        // `line` 은 길을 걷어 낸다. 여기서는 길이 곧 보일 것이다
        folder = context["path"].text
        refs = context["refs"].texts
        level = context["permission"].text.flatMap(Level.init)?.name
        guard !parts.isEmpty else { return nil }
    }

    /// 결과가 온 것의 수.
    public var done: Int { parts.count { !$0.text.isEmpty } }
    public var isGoing: Bool { parts.contains { $0.state == .working || $0.state == .waiting } }
    public var hasContext: Bool { folder != nil || !refs.isEmpty || level != nil }
}

private extension Receipt.Part {
    init?(_ json: JSON) {
        guard let job = json["job"].ref else { return nil }
        let state: State =
            switch json["status"].text {
            case "planning", "running": .working
            case "queued": .waiting
            case "failed": .stopped
            case "canceled": .canceled
            default: .over
            }
        self.init(
            id: job, thread: json["line"].ref, title: json["title"].line ?? say("스레드"), request: json["request"].text ?? "",
            engine: AI(engine: json["engine"].text), state: state, text: json["text"].text ?? "")
    }
}

extension API {
    /// 방에서 밀려난 요청도 이것으로 읽는다.
    public static func receipt(_ id: Int, in project: String) -> Query<Receipt> { Query(get("/project/\(escape(project))/requests/\(id)")) }
}
