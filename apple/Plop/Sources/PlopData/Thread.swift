import Foundation

/// 줄 앞의 점. 어느 화면에서나 같은 뜻이다.
public enum Mark: String, Sendable, Hashable, CaseIterable {
    /// 하는 중: 작은 고리.
    case working
    /// 내 차례: 개나리 점.
    case mine
    /// 안 본 결과: 검은 점.
    case fresh
    /// 쉬는 중: 회색 점.
    case rest

    public init(phase: String?) {
        self =
            switch phase {
            case "me": .mine
            case "run": .working
            case "new": .fresh
            default: .rest
            }
    }

    /// 급한 것부터.
    public var order: Int {
        switch self {
        case .mine: 0
        case .working: 1
        case .fresh: 2
        case .rest: 3
        }
    }
}

/// 스레드 하나: 한 가지 일에 대한 말과 걸음과 결과.
public struct Chat: Readable, Identifiable {
    public struct End: Sendable, Equatable {
        /// 다 끝난 것이 아니라 여기까지 한 것.
        public var isSoFar: Bool
        public var head: String?
        public var shows: [Show]
        public var changes: Int
        public var job: Int?
    }

    public let id: Int
    public var title: String
    public var project: String?
    public var mark: Mark
    /// 제목 아래 한 줄.
    public var line: String?
    public var now: String?
    public var worker: AI?
    public var updated: Date?
    public var isPinned: Bool
    public var isArchived: Bool
    /// 나중에 보기로 한 때.
    public var later: Date?
    public var note: String?
    public var need: Need?
    public var steps: [Step]
    public var ais: [AI]
    public var end: End?
    /// 제목을 내가 지었다.
    public var isNamed: Bool
    /// 무엇으로 시작한 스레드인가.
    public var origin: Origin?

    public enum Origin: String, Sendable { case job, talk }

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        title = json["title"].line ?? say("새 스레드")
        project = json["project"].text
        need = json["need"].one()
        mark = need != nil ? .mine : Mark(phase: json["phase"].text)
        now = json["now"].line
        line = need?.sub ?? json["sub"].line ?? json["state"].line
        worker = AI(engine: json["now_ai"].text)
        updated = json["updated"].date
        isPinned = json["pinned"].on
        isArchived = json["archived"].on
        later = json["later"].date
        note = json["memo"].text
        steps = Step.list(json["steps"])
        ais = json["ai"].texts.compactMap { AI(engine: $0) }
        end = Self.end(json["end"])
        isNamed = json["title_by"].text == "user"
        origin = json["origin"].text.flatMap(Origin.init)
    }

    private static func end(_ json: JSON) -> End? {
        guard case .object = json else { return nil }
        return End(
            isSoFar: json["kind"].text == "sofar", head: json["head"].line, shows: json["show"].all(), changes: json["changes_n"].int ?? 0,
            job: json["job"].ref)
    }
}
