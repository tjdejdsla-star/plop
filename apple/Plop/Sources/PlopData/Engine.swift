import Foundation

/// 이 컴퓨터에 이어 둔 AI 하나.
public struct Engine: Readable, Identifiable {
    public enum Link: Sendable, Hashable {
        case ready
        case signIn
        case install
        case missing
    }

    /// 고를 수 있는 모델.
    public struct Model: Sendable, Hashable, Identifiable {
        public var id: String
        public var name: String
        public var note: String?
        public var efforts: [Effort]
    }

    public let id: String
    public var ai: AI
    public var name: String
    public var link: Link
    /// 지금 어떤지 말로.
    public var line: String?
    public var isBusy: Bool
    public var isHidden: Bool
    /// 사용량이 다 되어 쉬는 때까지.
    public var restsUntil: String?
    public var whyOff: String?
    public var models: [Model]

    public init?(_ json: JSON) {
        guard let id = json["name"].text ?? json["id"].text, let ai = AI(engine: id) else { return nil }
        self.id = id
        self.ai = ai
        name = json["label"].line ?? json["title"].line ?? (ai == .local ? id : ai.name)
        let way = json["link"]
        link = Self.link(way["state"].text ?? json["state"].text, isReady: json["ok"].on)
        line = way["say"].line ?? json["say"].line ?? way["note"].line
        isBusy = way["busy"].on || json["busy"].on
        isHidden = way["hide"].on
        restsUntil = json["rest_until"].text ?? json["cool"].text
        whyOff = json["off_why"].line
        models = json["choices"].list.compactMap { c in
            guard let id = c["id"].text, let name = c["name"].line ?? c["title"].line else { return nil }
            return Model(id: id, name: name, note: c["note"].line, efforts: c["efforts"].list.compactMap { Effort(said: $0.text ?? $0["id"].text) })
        }
    }

    private static func link(_ state: String?, isReady: Bool) -> Link {
        switch state {
        case "ready": .ready
        case "login": .signIn
        case "install": .install
        case "none": .missing
        default: isReady ? .ready : .signIn
        }
    }

    public var canWork: Bool { link == .ready && restsUntil == nil && whyOff == nil }
}

/// 이어 둔 AI 들과, 누구에게 무엇을 맡기는지.
public struct Engines: Readable {
    public enum Role: String, Sendable, CaseIterable { case talk, plan, work }
    /// 가장 잘할 것을 고르나, 정한 차례대로 하나.
    public enum Choosing: String, Sendable, CaseIterable { case best, order }
    public enum Saving: String, Sendable, CaseIterable { case quality, balance, save }

    /// 차례 하나에 앉은 AI.
    public struct Seat: Sendable, Hashable, Identifiable {
        public var engine: String
        public var model: String?
        public var effort: Effort?
        public var id: String { "\(engine):\(model ?? "")" }

        public init(engine: String, model: String? = nil, effort: Effort? = nil) {
            self.engine = engine
            self.model = model
            self.effort = effort
        }

        var body: JSON {
            model == nil && effort == nil ? .string(engine) : ["engine": .string(engine), "model": JSON(model), "effort": JSON(effort?.rawValue)]
        }
    }

    public var all: [Engine]
    public var roles: [Role: [Seat]]
    public var choosing: Choosing
    public var saving: Saving

    public init?(_ json: JSON) {
        all = json["engines"].all()
        guard !all.isEmpty else { return nil }
        roles = [:]
        for role in Role.allCases {
            roles[role] = json["roles"][role.rawValue].list.compactMap { s in
                (s["engine"].text ?? s.text).map { Seat(engine: $0, model: s["model"].text, effort: Effort(said: s["effort"].text)) }
            }
        }
        choosing = json["route"]["mode"].text.flatMap(Choosing.init) ?? .best
        saving = json["route"]["save"].text.flatMap(Saving.init) ?? .balance
    }
}

/// 얼마나 썼나.
public struct Usage: Readable {
    public struct Window: Sendable, Equatable, Identifiable {
        public var name: String
        /// 0 에서 1 까지.
        public var share: Double
        public var resets: String?
        /// 이대로 쓰면 언제 다 차는지.
        public var forecast: String?
        public var id: String { name }
    }

    public struct Plan: Sendable, Equatable, Identifiable {
        public enum Kind: String, Sendable { case sub, key, local }
        public var ai: AI
        public var name: String
        public var kind: Kind
        public var plan: String?
        public var account: String?
        public var isGood: Bool
        public var isWaiting: Bool
        public var windows: [Window]
        public var cost: String?
        public var line: String?
        public var isGuess: Bool
        public var id: String { "\(ai.rawValue)|\(name)|\(account ?? "")" }
    }

    /// 곧 다 찰 것.
    public struct Reach: Sendable, Equatable {
        public var ai: AI
        public var text: String
    }

    public var plans: [Plan]
    public var reach: Reach?
    /// 하루에 끝낸 일의 수, 오래된 날부터 이레.
    public var days: [Int]
    /// 사용량 읽기를 꺼 두었다.
    public var isOff: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        plans = json["plans"].list.compactMap(Self.plan)
        let r = json["reach"]
        reach = r["say"].line.flatMap { text in AI(engine: r["ai"].text).map { Reach(ai: $0, text: text) } }
        days = json["days"].list.compactMap { $0.int ?? $0["n"].int }
        isOff = json["read_off"].on
        // 옛 본체는 Claude 의 두 숫자만 준다
        if plans.isEmpty { plans = Self.old(json) }
    }

    private static func plan(_ p: JSON) -> Plan? {
        guard let ai = AI(engine: p["ai"].text ?? p["name"].text) else { return nil }
        let windows = p["windows"].list.compactMap { w in
            w["pct"].double.map {
                Window(name: w["name"].line ?? say("사용량"), share: share($0), resets: w["reset"].line, forecast: w["hitSay"].line)
            }
        }
        return Plan(
            ai: ai, name: p["name"].line ?? ai.name, kind: p["kind"].text.flatMap(Plan.Kind.init) ?? .sub, plan: p["plan"].line,
            account: p["account"].text, isGood: p["state"].text != "off", isWaiting: p["state"].text == "wait", windows: windows,
            cost: p["cost"].text, line: p["say"].line, isGuess: p["est"].on)
    }

    private static func old(_ json: JSON) -> [Plan] {
        let windows = [("five", "fiveReset", say("5시간")), ("week", "weekReset", say("이번 주"))].compactMap { key, reset, name in
            json[key].double.map { Window(name: name, share: share($0), resets: json[reset].line, forecast: nil) }
        }
        guard !windows.isEmpty else { return [] }
        return [
            Plan(
                ai: .claude, name: AI.claude.name, kind: .sub, plan: nil, account: nil, isGood: true, isWaiting: false, windows: windows, cost: nil,
                line: nil, isGuess: json["est"].on)
        ]
    }

    private static func share(_ percent: Double) -> Double { min(1, max(0, percent / 100)) }
}

/// 사용량이나 연결 때문에 위에 띄우는 알림 한 줄.
public struct Limit: Readable, Identifiable {
    public let id: String
    public var text: String
    public var short: String?
    /// 멈춘 것. 아니면 곧 찬다는 귀띔.
    public var isStop: Bool
    public var ai: AI?
    public var until: Date?

    public init?(_ json: JSON) {
        guard let text = json["text"].line else { return nil }
        self.text = text
        id = json["key"].text ?? text
        short = json["short"].line
        isStop = json["level"].text == "stop"
        ai = AI(engine: json["by"].text)
        until = json["until"].date
    }
}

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
            case .allow: say("바로 하기")
            case .remember: say("한 번 묻고 기억")
            case .ask: say("늘 묻기")
            case .block: say("막기")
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

    private static func kind(_ json: JSON) -> Kind? {
        guard let id = json["id"].text, let name = json["label"].line else { return nil }
        let mode = json["mode"].text.flatMap(Mode.init) ?? .ask
        return Kind(
            id: id, name: name, about: json["desc"].line, mode: mode, usual: json["default"].text.flatMap(Mode.init) ?? mode,
            modes: json["modes"].texts.compactMap(Mode.init))
    }
}
