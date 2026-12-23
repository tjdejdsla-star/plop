import Foundation

/// 때가 되면 저절로 하는 일.
public struct Booking: Readable, Identifiable {
    public enum Repeat: Sendable, Hashable {
        case once
        case daily
        /// 월요일이 0.
        case weekly([Int])
        /// 매달 며칠. -1 이면 마지막 날.
        case monthly(Int)
        /// 매달 몇째 주 무슨 요일.
        case nth(Int, weekday: Int)
        /// 몇 분마다.
        case every(Int)
    }

    /// 무엇을 지켜보는 자동화인가.
    public struct Watch: Sendable, Equatable {
        public var file: String?
        public var web: String?
        /// 새 메일이 왔을 때.
        public var isMail: Bool
    }

    /// 사람이 몸으로 가는 약속. 알릴 때와 따로, 달력에 보일 날과 때.
    public struct Event: Sendable, Equatable {
        public var title: String
        public var day: String
        public var time: String?
    }

    /// 한 차례가 어떻게 됐나.
    public enum Health: String, Sendable { case ok, failed, running, skipped }

    /// 지난 차례 하나.
    public struct Run: Readable, Identifiable {
        public let id: Int
        public var at: Date?
        public var title: String?
        public var note: String?
        public var health: Health
        /// 때가 되어서가 아니라 내가 눌러서 한 것.
        public var isByHand: Bool
        public var thread: Int?

        public init?(_ json: JSON) {
            guard let at = json["at"].int else { return nil }
            id = at
            self.at = json["at"].date
            title = json["title"].line
            note = json["note"].line
            // 알림만 하는 차례에는 일이 없다
            health = json["skipped"].on ? .skipped : json["failed"].on ? .failed : json["ok"].on || !json["jobs"].on ? .ok : .running
            isByHand = json["manual"].on
            thread = json["thread"].ref
        }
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
    /// 하는 시각("08:00").
    public var time: String?
    /// 매주면 1, 격주면 2.
    public var weeks: Int
    public var isOn: Bool
    public var isQuiet: Bool
    public var runs: Int
    public var left: Int?
    public var until: String?
    /// 이때까지만 한다.
    public var ends: Date?
    public var last: Last?
    public var health: Health?
    /// 한 번에 얼마나 쓰는지 말로.
    public var cost: String?
    /// 일을 하지 않고 알리기만 한다.
    public var isReminder: Bool
    public var event: Event?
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
        time = json["rule"]["at"].text
        weeks = json["rule"]["every"].int ?? 1
        when = json["say"].line ?? json["repeat"].line ?? Self.words(rule, at: json["rule"]["at"].text)
        next = json["next_say"].line
        nextAt = json["next"].date
        isOn = json["status"].text == "on"
        isQuiet = json["quiet"].on
        runs = json["runs"].int ?? 0
        left = json["left"].int
        until = json["until_say"].line
        ends = json["until"].date
        let l = json["last"]
        health = json["health"].text.flatMap(Health.init)
        last = l.on ? Last(at: l["at"].date, isGood: l["ok"].bool ?? (health != .failed), text: l["error"].line ?? l["note"].line) : nil
        cost = json["cost"]["say"].line
        isReminder = json["kind"].text == "remind"
        let e = json["event"]
        event = e["title"].line.flatMap { title in e["day"].text.map { Event(title: title, day: $0, time: e["time"].text) } }
        project = json["project"].text
        worker = AI(engine: json["engine"].text)
        thread = json["thread"].ref
        let c = json["checks"]
        watch = c.on ? Watch(file: c["file"].line, web: c["url"].text, isMail: c["mail"].on) : nil
    }

    private static func rule(_ json: JSON) -> Repeat {
        switch json["type"].text {
        case "daily": .daily
        case "weekly": .weekly(json["days"].list.compactMap(\.int))
        case "monthly": json["nth"].int.map { .nth($0, weekday: json["wd"].int ?? 0) } ?? .monthly(json["day"].int ?? 1)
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
            return say("매주 \(Set(days).sorted().map { weekday($0) }.joined(separator: "·"))") + at
        case .monthly(let day): return (day < 0 ? say("매달 마지막 날") : say("매달 \(day)일")) + at
        case .nth(let n, let day): return say("매달 \(n)번째 \(weekday(day))요일") + at
        case .every(let minutes):
            return minutes % 60 == 0 ? say("\(minutes / 60)시간마다") : say("\(minutes)분마다")
        }
    }

    private static func weekday(_ day: Int) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.locale = Bundle.module.preferredLocalizations.first.map(Locale.init)
        // 본체는 월요일을 0 으로, 달력은 일요일을 0 으로 센다
        return calendar.shortWeekdaySymbols[((day % 7) + 8) % 7]
    }
}

/// 이런 것도 시킬 수 있다고 보여 주는 보기 한 묶음.
public struct BookingIdeas: Readable, Identifiable {
    public struct Item: Sendable, Equatable, Identifiable {
        public var title: String
        /// 고르면 그대로 적히는 말.
        public var text: String
        public var id: String { text }
    }

    public let id: String
    public var items: [Item]

    public init?(_ json: JSON) {
        guard let name = json["group"].text else { return nil }
        id = name
        items = json["items"].list.compactMap { i in i["text"].text.map { Item(title: i["label"].line ?? $0, text: $0) } }
    }
}

/// 새 자동화를 정하기 전에 보여 주는 것.
public struct BookingDraft: Readable {
    public var when: String?
    public var what: String?
    public var tell: String?
    /// 하기 전에 묻는지 말로.
    public var asks: String?
    public var until: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        when = json["when"].line
        what = json["what"].line
        tell = json["tell"].line
        asks = json["ask"].line
        until = json["until"].line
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
        when = Self.spoken(json["when_label"].line ?? json["when"].line)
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
    /// 붙였거나 맡겼거나 그만두었다. 더 고를 것이 없다.
    public var isOver: Bool
    /// 왜 이렇게 짰는지와, 한 번 봐 주면 좋을 한 가지.
    public var why: String?
    public var check: String?
    public var input: String?
    public var output: String?
    /// 붙이기 전에 이어야 할 것("캘린더 연결").
    public var needs: [String]
    /// AI 가 매번 따를 지시.
    public var prompt: String?
    /// 하는 일이 같은, 이미 있는 기능의 이름.
    public var same: String?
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
        when = Addon.spoken(view["when_label"].line)
        rights = view["perms"].list.compactMap { $0["label"].line ?? $0.line }
        line = json["say"].line
        acts = json["acts"].all()
        error = json["error"].line
        isOver = ["attached", "sent", "dropped"].contains(json["state"].text)
        why = json["why"].line
        check = json["check"].line
        input = view["input"].line
        output = view["output"].line
        needs = view["needs"].texts
        prompt = view["prompt"].text
        same = view["same"]["name"].line
        isThinking = json["state"].text == "thinking" || json["state"].text == "wait"
        addon = json["addon"].text
        job = json["job"].ref
    }
}
