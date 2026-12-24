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
        /// 지금 이것을 보고 있는 기기.
        public var isMe: Bool
        /// 이 폰이 Mac 화면을 볼 수 있게 두었나.
        public var canWatch: Bool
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
    /// 내 Apple 계정의 기기를 QR 없이 잇나. 이 컴퓨터의 앱이 그렇게 할 수 없으면 nil.
    public var takesFamily: Bool?
    /// 지금 보여 주는 짝짓기 글(QR).
    public var pairing: Pairing?

    /// 이름을 알리지 않은 기기를 부르는 말.
    private static func plain(_ kind: String?) -> String {
        switch kind?.lowercased() {
        case "ipad": say("아이패드")
        case "mac", "macos": "Mac"
        case "windows": "Windows PC"
        default: say("아이폰")
        }
    }

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        name = json["mac"].text ?? json["mac"]["name"].text
        phones = json["devices"].list.compactMap { d in
            guard let id = d["id"].text else { return nil }
            return Phone(
                id: id, name: d["name"].line ?? Self.plain(d["kind"].text), seen: d["seen"].date, ways: d["via"].texts.compactMap(Phone.Way.init),
                hasNotice: d["push"].on, isMe: d["me"].on, canWatch: d["screen"].bool ?? true)
        }
        if json["relay_on"].on {
            relay = json["relay_online"].on ? .on : .broken(json["relay_error"].line)
        } else {
            relay = .off
        }
        relayLine = json["relay_say"].line
        isNearOn = json["lan"]["on"].on
        takesFamily = json["family"].bool
        pairing = json["pairing"].one()
    }
}

/// 폰이 찍을 짝짓기 그림의 글.
public struct Pairing: Readable {
    public var code: String
    /// 이때까지만 쓸 수 있다.
    public var until: Date?

    public init?(_ json: JSON) {
        guard let code = json["qr"].text ?? json["url"].text ?? json["code"].text ?? json.text else { return nil }
        self.code = code
        until = json["expires_in"].double.map { Date(timeIntervalSinceNow: $0) }
    }
}

/// 내 계정의 폰에 건넬 말.
public struct FamilyWord: Readable {
    /// 이 컴퓨터의 방. 말을 놓고 거둘 자리의 이름이다
    public var room: String
    /// 꺼 두었으면 nil.
    public var code: String?

    public init?(_ json: JSON) {
        guard let room = json["room"].text else { return nil }
        (self.room, code) = (room, json["code"].text)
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
            case .off: say("끔")
            }
        }
    }

    public enum When: String, Sendable, CaseIterable {
        case away, always, off

        public var name: String {
            switch self {
            case .away: say("Mac 안 쓸 때만")
            case .always: say("항상")
            case .off: say("끔")
            }
        }
    }

    /// 기기 하나가 받을 것.
    public enum Take: String, Sendable, CaseIterable {
        case all, mine = "me"

        public var name: String { self == .all ? say("모두") : say("내 차례만") }
    }

    public enum Sound: String, Sendable, CaseIterable {
        case all, ask, off

        public var name: String {
            switch self {
            case .all: say("모두")
            case .ask: say("내 차례만")
            case .off: say("끔")
            }
        }
    }

    /// 본체가 받는 조용한 시간들.
    public static let spans = ["22:00-07:00", "23:00-07:00", "00:00-08:00"]

    /// 지금 조용한 시간이다.
    public var isQuiet: Bool
    /// 조용히 하는 시간. `spans` 가운데 하나.
    public var quiet: String?
    public var isPushOn: Bool
    public var canTest: Bool
    public var line: String?
    public var phones: Int
    public var done: When
    public var problem: When
    public var news: When
    public var view: View
    public var sound: Sound
    /// 알림에 내용을 적지 않는다.
    public var hides: Bool
    /// 같은 스레드의 알림을 한 줄로 모은다.
    public var folds: Bool
    /// plop 밖에서 시킨 AI 의 일도 알린다.
    public var tellsOutside: Bool
    public var mutedProjects: [String]
    public var mutedThreads: [Int]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isQuiet = json["quiet"].on
        quiet = json["span"].text
        isPushOn = json["push"]["on"].on
        canTest = json["push"]["can_test"].on
        line = json["push"]["say"].line
        phones = json["push"]["devices"].int ?? json["push"]["devices"].list.count
        done = json["done"].text.flatMap(When.init) ?? .away
        problem = json["problem"].text.flatMap(When.init) ?? .away
        news = json["news"].text.flatMap(When.init) ?? .away
        view = json["news_view"].text.flatMap(View.init) ?? .each
        sound = json["sound"].text.flatMap(Sound.init) ?? .all
        hides = json["hide"].on
        folds = json["fold"].on
        tellsOutside = json["outside"].on
        mutedProjects = json["mute"]["projects"].texts
        mutedThreads = json["mute"]["threads"].list.compactMap(\.ref)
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
    public enum Fix: String, Sendable {
        /// plop 이 바로 고친다.
        case now = "fix"
        case install, login, open, update, backup, settings
    }
    /// 어느 설정 장의 일인가.
    public enum Place: String, Sendable { case data, link, login, update, perm }

    public let id: String
    public var place: Place
    public var text: String
    public var fix: Fix?
    public var fixLabel: String?

    public init?(_ json: JSON) {
        guard let text = json["say"].line ?? json["name"].line else { return nil }
        self.text = text
        id = json["id"].text ?? text
        place = json["kind"].text.flatMap(Place.init) ?? .data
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
    /// 밤에 저절로 올린다. 아니면 묻기만 한다.
    public var isAuto: Bool
    /// 미리 보기 판도 받는다.
    public var isBeta: Bool
    /// 언제 저절로 올리는지.
    public var plan: String?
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
        isAuto = json["prefs"]["auto"].text == "night"
        isBeta = json["prefs"]["channel"].text == "beta"
        plan = json["auto"].line
        line = json["say"].line
        notes = json["notes"].text
        error = json["fail"].line
    }
}

/// 기억 한 장: 나에 대한 것, 또는 프로젝트 하나에 대한 것. 글로 고친다.
public struct Sheet: Readable, Identifiable {
    public let id: String
    public var title: String
    public var isMe: Bool
    public var count: Int
    public var updated: Date?
    /// 한 장을 열었을 때만 온다.
    public var text: String?
    public var version: String?
    public var hint: String?
    /// 남길 때 비밀처럼 보여서 뺀 줄의 수.
    public var skipped: Int

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        skipped = json["skipped"].list.count
        title = json["title"].line ?? id
        isMe = json["kind"].text == "me"
        count = json["n"].int ?? 0
        updated = json["updated"].date
        if case .string(let s) = json["text"] { text = s }
        version = json["ver"].text
        hint = json["hint"].line
    }
}

/// 결과 글을 얼마나 자세히 보여 주나.
public enum Depth: String, Sendable, CaseIterable {
    case easy, mid, pro

    public var name: String {
        switch self {
        case .easy: say("요약")
        case .mid: say("파일명 포함")
        case .pro: say("전체 정보")
        }
    }
}
