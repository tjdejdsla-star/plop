import Foundation

/// 때가 되면 저절로 하는 일.
public struct Booking: Readable, Identifiable {
    public enum Repeat: Sendable, Hashable {
        case once
        case daily
        /// 월요일이 0.
        case weekly([Int])
        case monthly(Int)
        /// 몇 분마다.
        case every(Int)
    }

    /// 무엇을 지켜보는 자동화인가.
    public struct Watch: Sendable, Equatable {
        public var file: String?
        public var web: String?
        public var mail: String?
    }

    public struct Last: Sendable, Equatable {
        public var at: Date?
        public var isGood: Bool
        public var text: String?
    }

    public let id: Int
    public var title: String
    /// 시킨 말 그대로.
    public var asked: String?
    /// 언제 하는지 말로("매일 아침 8시").
    public var when: String
    /// 다음에 언제인지 말로.
    public var next: String?
    public var nextAt: Date?
    public var rule: Repeat
    public var isOn: Bool
    public var isQuiet: Bool
    public var runs: Int
    public var left: Int?
    public var until: String?
    public var last: Last?
    public var project: String?
    public var worker: AI?
    public var thread: Int?
    public var watch: Watch?

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        asked = json["text"].text
        title = json["title"].line ?? json["text"].line ?? say("자동으로 할 일")
        rule = Self.rule(json["rule"])
        when = json["say"].line ?? json["repeat"].line ?? Self.words(rule, at: json["rule"]["at"].text)
        next = json["next_say"].line
        nextAt = json["next"].date
        isOn = json["status"].text == "on"
        isQuiet = json["quiet"].on
        runs = json["runs"].int ?? 0
        left = json["left"].int
        until = json["until_say"].line
        let l = json["last"]
        last = l.on ? Last(at: l["at"].date, isGood: l["ok"].bool ?? true, text: l["error"].line ?? l["note"].line) : nil
        project = json["project"].text
        worker = AI(engine: json["engine"].text)
        thread = json["thread"].ref
        let c = json["checks"]
        watch = c.on ? Watch(file: c["file"].line, web: c["url"].text, mail: c["mail"].line) : nil
    }

    private static func rule(_ json: JSON) -> Repeat {
        switch json["type"].text {
        case "daily": .daily
        case "weekly": .weekly(json["days"].list.compactMap(\.int))
        case "monthly": .monthly(json["day"].int ?? 1)
        case "every": .every(json["min"].int ?? json["every"].int ?? 60)
        default: .once
        }
    }

    /// 본체가 말로 적어 주지 않았을 때 쓰는 말.
    static func words(_ rule: Repeat, at time: String?) -> String {
        let at = time.map { " \($0)" } ?? ""
        switch rule {
        case .once: return say("한 번") + at
        case .daily: return say("매일") + at
        case .weekly(let days):
            // 본체는 월요일을 0 으로, 달력은 일요일을 0 으로 센다
            var calendar = Calendar(identifier: .gregorian)
            calendar.locale = Bundle.module.preferredLocalizations.first.map(Locale.init)
            let on = Set(days).sorted().filter((0..<7).contains).map { calendar.shortWeekdaySymbols[($0 + 1) % 7] }
            return say("매주 \(on.joined(separator: "·"))") + at
        case .monthly(let day): return say("매달 \(day)일") + at
        case .every(let minutes):
            return minutes % 60 == 0 ? say("\(minutes / 60)시간마다") : say("\(minutes)분마다")
        }
    }
}

/// 새 자동화를 정하기 전에 보여 주는 것.
public struct BookingDraft: Readable {
    public var when: String?
    public var what: String?
    public var tell: String?
    /// 더 알아야 하는 것.
    public var question: String?
    public var until: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        when = json["when"].line
        what = json["what"].line
        tell = json["tell"].line
        question = json["ask"].line
        until = json["until"].line
    }
}

/// 신호를 보내오는 곳(메일, 저장소 같은 것).
public struct Signal: Readable, Identifiable {
    public enum Move: String, Sendable {
        /// 나에게 먼저 묻는다.
        case ask
        /// 바로 한다.
        case run
    }

    public let id: String
    public var name: String
    public var isOn: Bool
    public var move: Move
    public var last: String?
    public var error: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["label"].line ?? id
        isOn = json["on"].on
        move = json["do"].text.flatMap(Move.init) ?? .ask
        last = json["last"].line ?? json["last"]["text"].line
        error = json["error"].line
    }
}

/// 말로 더해 만든 기능 하나.
public struct Addon: Readable, Identifiable {
    public let id: String
    public var name: String
    public var about: String?
    public var isOn: Bool
    public var isBusy: Bool
    public var when: String?
    public var error: String?
    public var last: Booking.Last?
    public var canEdit: Bool
    public var canRemove: Bool
    /// plop 에 처음부터 든 것.
    public var isBuiltIn: Bool
    public var isTool: Bool
    public var asked: String?
    public var use: String?
    public var rights: [String]

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["name"].line ?? json["label"].line ?? id
        about = json["about"].line
        isOn = json["on"].on
        isBusy = json["busy"].on
        when = json["when_label"].line ?? json["when"].line
        error = json["error"].line
        let l = json["last"]
        last = l.on ? Booking.Last(at: l["at"].date, isGood: l["ok"].bool ?? true, text: l["note"].line ?? l["did"].line) : nil
        canEdit = json["editable"].on
        canRemove = json["removable"].on
        isBuiltIn = json["builtin"].on
        isTool = json["kind"].text == "tool"
        asked = json["prompt"].text
        use = json["use"].line
        rights = json["perms"].list.compactMap { $0["label"].line ?? $0.line }
    }
}

/// 기능을 만들기 전의 계획.
public struct AddonPlan: Readable, Identifiable {
    public let id: String
    /// 내가 적은 말.
    public var asked: String?
    public var name: String?
    public var about: String?
    public var when: String?
    public var rights: [String]
    /// 붙일지 묻는 말과 단추. 계획이 다 섰을 때만 있다.
    public var line: String?
    public var acts: [Need.Act]
    public var isThinking: Bool
    public var error: String?
    public var addon: String?
    public var job: Int?

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        asked = json["text"].text
        let view = json["view"]
        name = view["name"].line
        about = view["about"].line
        when = view["when_label"].line
        rights = view["perms"].list.compactMap { $0["label"].line ?? $0.line }
        line = json["say"].line
        acts = json["acts"].all()
        error = json["error"].line
        isThinking = json["state"].text == "thinking" || json["state"].text == "wait"
        addon = json["addon"].text
        job = json["job"].ref
    }
}
