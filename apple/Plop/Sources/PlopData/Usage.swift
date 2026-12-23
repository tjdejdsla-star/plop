import Foundation

/// 얼마나 썼나.
public struct Usage: Readable {
    public struct Window: Sendable, Equatable, Identifiable {
        public var name: String
        /// 이 모델만 따로 재는 것이면 그 이름.
        public var group: String?
        /// 0 에서 1 까지.
        public var share: Double
        /// 언제 다시 차는지. 말로 바꿀 때는 `Moment.next`.
        public var resets: Date?
        /// 이대로 쓰면 언제 다 차는지.
        public var forecast: String?
        public var id: String { "\(group ?? "")|\(name)" }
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
        /// 이번 달에 낸 돈(달러).
        public var cost: Double?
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
    /// 이번 주에 맡긴 일과 AI 가 일한 시간을 적은 말.
    public var week: String?
    /// 사용량 읽기를 꺼 두었다.
    public var isOff: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        plans = json["plans"].list.compactMap(Self.plan)
        let r = json["reach"]
        reach = r["say"].line.flatMap { text in AI(engine: r["ai"].text).map { Reach(ai: $0, text: text) } }
        days = json["days"].list.compactMap { $0.int ?? $0["n"].int }
        week = json["mine"]["say"].line
        isOff = json["read_off"].on
        // 옛 본체는 Claude 의 두 숫자만 준다
        if plans.isEmpty { plans = Self.old(json) }
    }

    private static func plan(_ p: JSON) -> Plan? {
        guard let ai = AI(engine: p["ai"].text ?? p["name"].text) else { return nil }
        let windows = p["windows"].list.compactMap { w in
            w["pct"].double.map { Self.window(w["name"].line ?? say("사용량"), $0, w["reset"], group: w["group"].line, forecast: w["hitSay"].line) }
        }
        return Plan(
            ai: ai, name: p["name"].line ?? ai.name, kind: p["kind"].text.flatMap(Plan.Kind.init) ?? .sub, plan: p["plan"].line,
            account: p["account"].text, isGood: p["state"].text != "off", isWaiting: p["state"].text == "wait", windows: windows,
            cost: p["cost"].double, line: p["say"].line, isGuess: p["est"].on)
    }

    private static func old(_ json: JSON) -> [Plan] {
        let windows = [("five", "fiveReset", say("5시간")), ("week", "weekReset", say("이번 주"))].compactMap { key, reset, name in
            json[key].double.map { window(name, $0, json[reset]) }
        }
        guard !windows.isEmpty else { return [] }
        return [
            Plan(
                ai: .claude, name: AI.claude.name, kind: .sub, plan: nil, account: nil, isGood: true, isWaiting: false, windows: windows, cost: nil,
                line: nil, isGuess: json["est"].on)
        ]
    }

    private static func window(_ name: String, _ percent: Double, _ reset: JSON, group: String? = nil, forecast: String? = nil) -> Window {
        Window(name: name, group: group, share: min(1, max(0, percent / 100)), resets: reset.date, forecast: forecast)
    }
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

/// 한도에 걸려 다른 AI 가 대신 한 일. 풀리면 원래 맡을 AI 로 다시 할 수 있다.
public struct Redo: Readable, Identifiable {
    public let id: Int
    public var title: String
    /// 대신 한 AI 와 원래 맡을 AI 의 이름.
    public var did: String?
    public var want: String?
    public var isReady: Bool
    /// 아직이면 언제 풀리는지 말로.
    public var when: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].int, let title = json["title"].line else { return nil }
        self.id = id
        self.title = title
        did = json["did"].line
        want = json["want"].line
        isReady = json["ready"].on
        when = json["when"].line
    }
}
