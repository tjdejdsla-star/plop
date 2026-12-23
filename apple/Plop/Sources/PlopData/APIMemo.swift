import Foundation

// MARK: - 메모에 더 하는 것

extension API {
    /// 보관한 메모를 모두 지운다.
    public static let clearFolded = post("/memos/clear", ["state": "folded"])
    /// 메모를 프로젝트에 잇는다. nil 이면 뗀다.
    public static func set(project: String?, memo: Int) -> Call { post("/memos/\(memo)", ["program": .string(project ?? "")]) }

    /// 때를 본체가 읽는 말로 적는다. 화면에 보이는 말이 아니라 늘 한국어다.
    public static func words(for date: Date) -> String {
        let d = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: date)
        return "\(d.year ?? 0)년 \(d.month ?? 1)월 \(d.day ?? 1)일 \(clock(d.hour ?? 0, d.minute ?? 0))"
    }

    /// "오후 3시 5분"
    static func clock(_ hour: Int, _ minute: Int) -> String {
        "\(hour < 12 ? "오전" : "오후") \(hour % 12 == 0 ? 12 : hour % 12)시" + (minute == 0 ? "" : " \(minute)분")
    }
}

/// 지켜봐 달라고 말로 적은 것에 온 답.
public struct WatchAnswer: Readable {
    public var line: String?
    /// 무엇을 지켜볼지 알아들었다. 거짓이면 `line` 이 되묻는 말이다.
    public var isClear: Bool

    public init?(_ json: JSON) {
        line = json["say"].line
        isClear = json["did"].text != "ask"
    }
}

extension Addon {
    /// 내 기능의 때는 "매일 23:00" 으로 온다. 예약과 같은 말("매일 오후 11시")로 맞춘다.
    static func spoken(_ when: String?) -> String? {
        when?.replacing(/(\d{1,2}):(\d{2})/) { hit in
            guard let hour = Int(hit.1), let minute = Int(hit.2), hour < 24 else { return String(hit.0) }
            return API.clock(hour, minute)
        }
    }
}

// MARK: - 자동화를 손으로 고를 때

/// 언제 할지 손으로 고른 것. 본체는 때를 말로 받으므로 말로 바꿔 보낸다.
public struct Rhythm: Sendable, Hashable {
    public enum Kind: String, Sendable, CaseIterable { case once, daily, weekly, monthly, every }

    public var kind: Kind
    /// 한 번이면 날과 시각, 되풀이면 시각만 쓴다.
    public var at: Date
    /// 월요일이 0.
    public var weekdays: Set<Int>
    /// 매달 며칠. -1 이면 마지막 날.
    public var day: Int
    public var minutes: Int

    public init(_ kind: Kind = .daily, at: Date = .now, weekdays: Set<Int> = [0], day: Int = 1, minutes: Int = 60) {
        self.kind = kind
        self.at = at
        self.weekdays = weekdays
        self.day = day
        self.minutes = minutes
    }

    /// 처음 고를 때 보이는 것: 매일, 또는 내일, 아침 9시. 지금 시각을 그대로 두면 "오전 4시 39분"처럼 뜻 없는 때가 된다.
    public static var first: Rhythm {
        let calendar = Calendar.current
        let day = calendar.date(byAdding: .day, value: 1, to: .now) ?? .now
        return Rhythm(at: calendar.date(bySettingHour: 9, minute: 0, second: 0, of: day) ?? day)
    }

    /// 있는 자동화의 때. 손으로 고르는 칸에 담지 못하는 것(매달 몇째 주, 격주)이면 nil.
    public init?(_ booking: Booking) {
        let clock = booking.time.flatMap(Self.time) ?? booking.nextAt ?? .now
        switch booking.rule {
        case .once: self.init(.once, at: booking.nextAt ?? .now)
        case .daily: self.init(.daily, at: clock)
        case .weekly(let days): self.init(.weekly, at: clock, weekdays: Set(days))
        case .monthly(let day): self.init(.monthly, at: clock, day: day)
        case .every(let minutes): self.init(.every, minutes: minutes)
        case .nth: return nil
        }
    }

    private static func time(_ text: String) -> Date? {
        let parts = text.split(separator: ":").compactMap { Int($0) }
        guard parts.count == 2 else { return nil }
        return Calendar.current.date(bySettingHour: parts[0], minute: parts[1], second: 0, of: .now)
    }

    /// 본체가 읽는 말. 고를 것이 비었으면 nil.
    public var words: String? {
        let d = Calendar.current.dateComponents([.hour, .minute], from: at)
        let clock = API.clock(d.hour ?? 0, d.minute ?? 0)
        switch kind {
        case .once: return API.words(for: at)
        case .daily: return "매일 \(clock)"
        case .weekly:
            guard !weekdays.isEmpty else { return nil }
            let names = Array("월화수목금토일")
            return "매주 " + weekdays.sorted().filter(names.indices.contains).map { "\(names[$0])요일" }.joined(separator: " ") + " \(clock)"
        case .monthly: return day < 0 ? "매달 마지막 날 \(clock)" : "매달 \(day)일 \(clock)"
        case .every: return minutes % 60 == 0 ? "\(minutes / 60)시간마다" : "\(minutes)분마다"
        }
    }
}

// MARK: - 신호

extension API {
    /// 믿는 곳을 더하거나 뺀다. "*" 는 모두.
    public static func trust(_ who: String, in signal: String, _ on: Bool) -> Call {
        post("/signals/allow", ["source": .string(signal), "who": .string(who), "add": .bool(on)])
    }

    /// "블로그 멈추면 알려 줘" 를 읽어 지켜볼 것을 더하고 뺀다. 답은 한 일 한 줄.
    public static func watch(words: String) -> Query<WatchAnswer> {
        Query(post("/signals/server/say", ["text": .string(words)], patience: 40))
    }

    /// 다른 앱이 알릴 때 쓸 새 열쇠. 이때 한 번만 준다.
    public static let newDoorKey = Query<String>(post("/signals/hook", ["action": "rotate"])) { $0["key"].text }
    public static let forgetDoorKey = post("/signals/hook", ["action": "forget"])
    public static let testDoor = post("/signals/hook", ["action": "test"])
}

// MARK: - 내 기능

/// 기능을 말로 고친 답.
public struct AddonFix: Readable {
    /// 무엇을 고쳤는지.
    public var line: String?
    public var canUndo: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        line = json["note"].line
        canUndo = json["undo"].on
    }
}

/// 계획의 단추를 누른 답.
public struct PlanAnswer: Readable {
    public var plan: AddonPlan?
    public var line: String?
    public var addon: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        plan = json["plan"].one()
        line = json["note"].line
        addon = json["addon"]["id"].text
    }
}

extension API {
    public static func fix(addon id: String, _ words: String) -> Query<AddonFix> {
        Query(post("/addons/\(escape(id))/edit", ["text": .string(words)], patience: 90))
    }
    public static func undoFix(addon id: String) -> Call { post("/addons/\(escape(id))/edit/undo") }
    public static func set(addon id: String, prompt: String) -> Call { post("/addons/\(escape(id))", ["prompt": .string(prompt)]) }
    public static func press(plan call: Call) -> Query<PlanAnswer> {
        var call = call
        call.patience = 60
        return Query(call)
    }
}
