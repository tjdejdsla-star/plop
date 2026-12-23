import Foundation

/// 이 컴퓨터에 짝지은 폰과 이어짐.
public struct Phones: Readable {
    public struct Phone: Sendable, Equatable, Identifiable {
        public enum Way: String, Sendable { case near = "lan", far = "relay" }
        public var id: String
        public var name: String
        public var seen: Date?
        public var ways: [Way]
        public var hasNotice: Bool
    }

    public enum Relay: Sendable, Hashable {
        case off, on
        /// 켰지만 닿지 않는다. 왜인지.
        case broken(String?)
    }

    public var name: String?
    public var phones: [Phone]
    public var relay: Relay
    public var relayLine: String?
    public var isNearOn: Bool
    /// 지금 보여 주는 짝짓기 글(QR).
    public var pairing: Pairing?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        name = json["mac"].text ?? json["mac"]["name"].text
        phones = json["devices"].list.compactMap { d in
            guard let id = d["id"].text else { return nil }
            return Phone(
                id: id, name: d["name"].line ?? say("아이폰"), seen: d["seen"].date, ways: d["via"].texts.compactMap(Phone.Way.init),
                hasNotice: d["push"].on)
        }
        if json["relay_on"].on {
            relay = json["relay_online"].on ? .on : .broken(json["relay_error"].line)
        } else {
            relay = .off
        }
        relayLine = json["relay_say"].line
        isNearOn = json["lan"]["on"].on
        pairing = json["pairing"].one()
    }
}

/// 폰이 찍을 짝짓기 그림의 글.
public struct Pairing: Readable {
    public var code: String
    public var until: Date?

    public init?(_ json: JSON) {
        guard let code = json["qr"].text ?? json["url"].text ?? json["code"].text ?? json.text else { return nil }
        self.code = code
        until = json["until"].date ?? json["expires"].date
    }
}

/// 알림을 어떻게 받나.
public struct Notice: Readable {
    public enum View: String, Sendable, CaseIterable {
        case each = "alerts"
        case group, brief, off

        public var name: String {
            switch self {
            case .each: say("하나씩")
            case .group: say("묶어서")
            case .brief: say("하루 한 번")
            case .off: say("끄기")
            }
        }
    }

    public var isQuiet: Bool
    /// 조용히 하는 시간("23:00–07:00").
    public var quiet: String?
    public var isPushOn: Bool
    public var line: String?
    public var phones: Int
    public var tellsDone: Bool
    public var tellsProblem: Bool
    public var tellsNews: Bool
    public var view: View
    public var mutedProjects: [String]
    public var mutedThreads: [Int]
    public var hasSound: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isQuiet = json["quiet"].on
        let span = json["span"].texts
        quiet = span.count == 2 ? span.joined(separator: "–") : json["span"].text
        isPushOn = json["push"]["on"].on
        line = json["push"]["say"].line
        phones = json["push"]["devices"].int ?? json["push"]["devices"].list.count
        tellsDone = json["done"].bool ?? true
        tellsProblem = json["problem"].bool ?? true
        tellsNews = json["news"].bool ?? true
        view = json["news_view"].text.flatMap(View.init) ?? .each
        mutedProjects = json["mute"]["projects"].texts
        mutedThreads = json["mute"]["threads"].list.compactMap(\.ref)
        hasSound = json["sound"].bool ?? true
    }
}

/// 처음 켰을 때 할 것들.
public struct FirstRun: Readable {
    public enum Task: String, Sendable, CaseIterable { case send, phone, schedule }

    public var isShown: Bool
    /// 아직 쓸 수 있는 AI 가 없다.
    public var hasNoAI: Bool
    public var tasks: [Task]
    public var done: Set<Task>

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isShown = json["show"].on
        hasNoAI = json["no_ai"].on
        let all = json["todo"].list.compactMap { t in t["id"].text.flatMap(Task.init).map { ($0, t["done"].on) } }
        tasks = all.map(\.0)
        done = Set(all.filter(\.1).map(\.0))
    }
}

/// 고쳐야 할 것 하나.
public struct Problem: Readable, Identifiable {
    public enum Fix: String, Sendable { case install, login, open, update, backup, settings }

    public let id: String
    public var text: String
    public var fix: Fix?
    public var fixLabel: String?

    public init?(_ json: JSON) {
        guard let text = json["say"].line ?? json["name"].line else { return nil }
        self.text = text
        id = json["id"].text ?? text
        fix = json["action"]["do"].text.flatMap(Fix.init)
        fixLabel = json["action"]["label"].line
    }
}

/// 새 판.
public struct Update: Readable {
    public var current: String?
    public var latest: String?
    public var canUpdate: Bool
    public var canUndo: Bool
    public var isBusy: Bool
    public var isAuto: Bool
    public var line: String?
    public var notes: String?
    public var error: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        current = json["current"].text
        latest = json["latest"].text
        canUpdate = json["can"].on
        canUndo = json["undo"].on
        isBusy = json["busy"].on
        isAuto = json["auto"].on
        line = json["say"].line
        notes = json["notes"].text
        error = json["fail"].line
    }
}

/// 나에 대해 기억하는 것 하나.
public struct Trait: Readable, Identifiable {
    public let id: String
    public var text: String
    /// 아직 내가 맞다고 하지 않은 것.
    public var isMaybe: Bool

    public init?(_ json: JSON) {
        guard let text = json["text"].line ?? json["say"].line ?? json.line else { return nil }
        self.text = text
        id = json["id"].text ?? text
        isMaybe = json["state"].text == "maybe" || json["maybe"].on
    }
}

/// 결과 글을 얼마나 자세히 보여 주나.
public enum Depth: String, Sendable, CaseIterable {
    case easy, mid, pro

    public var name: String {
        switch self {
        case .easy: say("쉽게")
        case .mid: say("보통")
        case .pro: say("자세히")
        }
    }
}
