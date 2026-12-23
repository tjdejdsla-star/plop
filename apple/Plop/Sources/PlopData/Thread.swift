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
    }

    private static func end(_ json: JSON) -> End? {
        guard case .object = json else { return nil }
        return End(
            isSoFar: json["kind"].text == "sofar", head: json["head"].line, shows: json["show"].all(), changes: json["changes_n"].int ?? 0,
            job: json["job"].ref)
    }
}

/// 이 스레드가 내게 바라는 것 하나.
public struct Need: Readable {
    public enum Kind: String, Sendable {
        case ask, pick, ship, check, stuck, phone, signal, memo
        case addon = "addon_plan"
    }

    public struct Act: Readable, Hashable, Identifiable {
        public enum Move: Sendable, Hashable {
            case call(Call)
            /// 쓰는 칸을 열어 말로 답하기.
            case write
            /// 폰에서 할 일(전화, 문자, 길 찾기 같은 것).
            case phone(op: String, args: JSON, back: Call?)
            /// 누를 수 없다(이유는 글에 있다).
            case none
        }

        public let id: String
        public var label: String
        public var sub: String?
        /// plop 이 권하는 것.
        public var isBest: Bool
        public var isTucked: Bool
        public var move: Move

        public init?(_ json: JSON) {
            guard let label = json["label"].line else { return nil }
            self.label = label
            id = json["id"].text ?? label
            sub = json["sub"].line
            isBest = json["rec"].on
            isTucked = json["place"].text == "more"
            let (call, phone) = (json["call"], json["phone"])
            if let op = phone["op"].text {
                move = .phone(op: op, args: phone["args"], back: API.given(path: phone["back"]["path"].text, body: phone["back"]["body"]))
            } else if json["open"].text == "compose" {
                move = .write
            } else {
                move = API.given(path: call["path"].text, body: call["body"]).map(Move.call) ?? .none
            }
        }
    }

    /// 다른 스레드와 같은 것을 고치고 있다.
    public struct Clash: Sendable, Hashable {
        public var text: String
        public var sub: String?
        public var ais: [AI]
    }

    public var kind: Kind
    public var text: String
    public var sub: String?
    public var note: String?
    /// 여럿 가운데 고르는 꼴. 단추가 아니라 줄로 보인다.
    public var isChoice: Bool
    public var acts: [Act]
    public var shows: [Show]
    public var ask: Int?
    public var check: Int?
    public var job: Int?
    public var memo: Int?
    public var step: String?
    /// 시안을 펼쳐 고른다.
    public var opensDrafts: Bool
    /// 어디서 보면 되는지.
    public var place: String?
    public var web: URL?
    public var clash: Clash?

    public init?(_ json: JSON) {
        guard let text = json["text"].line else { return nil }
        self.text = text
        kind = json["kind"].text.flatMap(Kind.init) ?? .check
        sub = json["sub"].line
        note = json["note"].line
        isChoice = json["form"].text == "choose"
        acts = json["acts"].all()
        shows = json["show"].all()
        let ref = json["ref"].text ?? ""
        ask = ref.hasPrefix("ask:") ? json["ref"].tail : nil
        check = ref.hasPrefix("mine:") ? json["ref"].tail : nil
        job = json["job"].ref ?? (ref.hasPrefix("job:") ? json["ref"].tail : nil)
        memo = json["memo"].ref
        step = json["step"].line
        opensDrafts = json["open"].text == "drafts"
        place = json["where"]["how"].line ?? json["where"]["label"].line
        web = json["where"]["url"].text.flatMap(Web.init)?.url
        let c = json["clash"]
        clash = c["text"].line.map { Clash(text: $0, sub: c["sub"].line, ais: c["ai"].texts.compactMap { AI(engine: $0) }) }
    }
}
