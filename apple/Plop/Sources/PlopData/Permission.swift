import Foundation

/// AI 가 어디까지 스스로 하나.
public enum Level: String, Sendable, Hashable, CaseIterable, Comparable {
    case read, basic, manual, auto
    case full = "super"

    /// 차례대로 넓어진다.
    public static func < (a: Self, b: Self) -> Bool {
        (allCases.firstIndex(of: a) ?? 0) < (allCases.firstIndex(of: b) ?? 0)
    }

    public var name: String {
        switch self {
        case .read: "Read only"
        case .basic: "Basic"
        case .manual: "Manual"
        case .auto: "Auto"
        case .full: "Super"
        }
    }

    public var line: String {
        switch self {
        case .read: say("읽기만 해요")
        case .basic: say("처음 하는 것만 물어요")
        case .manual: say("무엇을 물을지 내가 정해요")
        case .auto: say("알아서 끝까지 해요")
        case .full: say("중요한 것만 확인해요")
        }
    }
}

/// 허용과 권한.
public struct Permission: Readable {
    public enum Mode: String, Sendable, CaseIterable {
        case allow, remember, ask, block

        public var name: String {
            switch self {
            case .allow: say("허용")
            case .remember: say("처음만 묻기")
            case .ask: say("늘 묻기")
            case .block: say("허용 안 함")
            }
        }
    }

    public struct Kind: Sendable, Equatable, Identifiable {
        public var id: String
        public var name: String
        public var about: String?
        public var mode: Mode
        public var usual: Mode
        public var modes: [Mode]
    }

    public struct Group: Sendable, Equatable, Identifiable {
        public var name: String
        public var kinds: [Kind]
        public var id: String { name }
    }

    public var level: Level
    /// 따로 정한 곳들의 단계. 이름은 프로젝트, 스레드 번호, 엔진.
    public var projects: [String: Level]
    public var threads: [Int: Level]
    public var engines: [String: Level]
    public var kinds: [Kind]
    /// Manual 에서 고르는 묶음.
    public var groups: [Group]
    /// 답이 없을 때 기다리는 시간(분).
    public var wait: Int
    public var remembered: Int

    public init?(_ json: JSON) {
        guard case .object = json, json["level"].text != nil else { return nil }
        level = json["level"].text.flatMap(Level.init) ?? .basic
        projects = json["level_projects"].fields.compactMapValues { $0.text.flatMap(Level.init) }
        engines = json["level_engines"].fields.compactMapValues { $0.text.flatMap(Level.init) }
        threads = Dictionary(
            json["level_threads"].fields.compactMap { key, value in
                guard let id = Int(key), let level = value.text.flatMap(Level.init) else { return nil }
                return (id, level)
            }, uniquingKeysWith: { $1 })
        let kinds = json["items"].list.compactMap(Self.kind)
        self.kinds = kinds
        groups = json["manual_groups"].list.compactMap { g in
            guard let name = g["title"].line else { return nil }
            let own = g["items"].list.compactMap { item in Self.kind(item) ?? kinds.first { $0.id == item.text } }
            return own.isEmpty ? nil : Group(name: name, kinds: own)
        }
        wait = json["ask_wait_min"].int ?? 0
        remembered = json["remembered"].int ?? 0
    }

    /// 따로 정하지 않은 말이 물려받는 단계. 좁은 데서 정한 것이 이긴다: 스레드, 프로젝트, AI, 전체의 차례.
    public func level(thread: Int?, project: String?, engine: String?) -> Level {
        thread.flatMap { threads[$0] } ?? project.flatMap { projects[$0] } ?? engine.flatMap { engines[$0] } ?? level
    }

    private static func kind(_ json: JSON) -> Kind? {
        guard let id = json["id"].text, let name = json["label"].line else { return nil }
        let mode = json["mode"].text.flatMap(Mode.init) ?? .ask
        return Kind(
            id: id, name: name, about: json["desc"].line, mode: mode, usual: json["default"].text.flatMap(Mode.init) ?? mode,
            modes: json["modes"].texts.compactMap(Mode.init))
    }
}

/// 다시 묻지 않기로 한 것.
public struct Grant: Readable, Identifiable {
    public let id: String
    public var title: String
    public var what: String?
    public var count: Int
    /// 허용한 날(2026-10-13).
    public var day: String?

    public init?(_ json: JSON) {
        guard let id = json["sig"].text else { return nil }
        self.id = id
        title = json["title"].line ?? id
        what = json["what"].text
        count = json["count"].int ?? 0
        day = json["day"].line
    }
}

/// 지나간 허용 하나.
public struct Passed: Readable, Identifiable {
    /// `waiting` 은 아직 답을 기다리는 것, `missed` 는 답이 없어 하지 않고 넘어간 것.
    public enum Way: String, Sendable { case auto, asked, denied, full = "super", waiting, missed }
    public let id: Int
    public var title: String
    /// 어느 일에서 나온 것인지.
    public var from: String?
    public var what: String?
    public var way: Way
    public var at: Date?
    public var job: Int?
    /// 막힌 것을 이번만 지나가게 할 수 있다.
    public var canPass: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        var way = json["kind"].text.flatMap(Way.init) ?? .asked
        // 본체는 고르는 물음도 함께 준다. 권한을 물은 것이 아니다
        if way == .asked {
            guard json["label"].line != nil else { return nil }
            // 허용하지 않은 것을 허용했다고 적지 않는다
            switch json["status"].text {
            case "pending": way = .waiting
            case "expired": way = .missed
            default: break
            }
        }
        self.id = id
        self.way = way
        from = json["from"].line
        title = json["label"].line ?? from ?? say("허용")
        what = json["what"].text
        at = json["at"].date
        job = json["job"].ref
        canPass = json["pass"].on
    }
}
