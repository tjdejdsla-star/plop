import Foundation

/// plop 이 도는 컴퓨터와 본체.
public struct Machine: Readable {
    /// 이 컴퓨터가 할 수 있는 일. 못 하는 것은 화면에서 감춘다.
    public enum Skill: String, Sendable { case screen, allow, terminal, awake, ports, update }

    public var name: String?
    public var isMac: Bool
    public var version: String?
    /// 본체를 켠 때.
    public var since: Date?
    public var skills: Set<Skill>

    public init?(_ json: JSON) {
        guard json["version"].text != nil else { return nil }
        name = json["computer"]["name"].line
        isMac = (json["computer"]["os"].text ?? json["platform"].text)?.hasPrefix("mac") ?? true
        version = json["version"].text
        since = json["up"].double.map { Date(timeIntervalSinceNow: -$0) }
        skills = Set(json["computer"]["can"].fields.filter(\.value.on).keys.compactMap(Skill.init))
    }
}

/// 일하는 동안 잠들지 않게.
public struct Awake: Readable {
    public var isOn: Bool
    /// 일이 없을 때도 깨워 둔다.
    public var isAlways: Bool
    /// 지금 붙들고 있다.
    public var isHolding: Bool

    public init?(_ json: JSON) {
        guard json["available"].on else { return nil }
        isOn = json["on"].on
        isAlways = json["always"].on
        isHolding = json["holding"].on
    }
}

/// 터미널에서 쓰는 `plop` 명령.
public struct TermCommand: Readable {
    public var isOn: Bool
    public var hint: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isOn = json["installed"].on
        hint = json["hint"].text
    }
}

/// 따로 폴더를 고르지 않은 일이 모이는 곳.
public struct WorkPlace: Readable {
    public var path: String
    public var name: String

    public init?(_ json: JSON) {
        guard let path = json["work_dir"].text else { return nil }
        self.path = path
        name = URL(filePath: path).lastPathComponent
    }
}

/// 이 컴퓨터에서 켜고 끄는 것 하나(설정 파일에 적어 둔 서버나 프로그램).
public struct Service: Readable, Identifiable {
    public struct Act: Sendable, Equatable, Identifiable {
        public let id: String
        public var name: String
        public var asks: Bool
    }

    public let id: String
    public var name: String
    /// 알 수 없으면 nil.
    public var isOn: Bool?
    public var acts: [Act]
    public var note: String?
    /// 지금 하는 중인 일.
    public var busy: String?
    /// 마지막에 안 된 까닭.
    public var fault: String?
    /// 꺼지면 알린다.
    public var isWatched: Bool
    public var downSince: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["label"].line ?? id
        isOn = switch json["state"].text {
        case "on": true
        case "off": false
        default: nil
        }
        acts = json["actions"].list.compactMap { a in
            a["id"].text.map { Act(id: $0, name: a["label"].line ?? $0, asks: a["confirm"].on) }
        }
        note = json["note"].line
        busy = json["busy"].line
        fault = json["last"]["ok"].bool == false ? json["last"]["text"].line ?? json["last"]["say"].line : nil
        isWatched = json["watch"].on
        downSince = json["down_since"].text
    }
}

// MARK: - 저장 공간

/// 무엇이 얼마나 쓰나.
public struct Storage: Readable {
    public struct Part: Sendable, Equatable, Identifiable {
        public let id: String
        public var name: String
        public var about: String?
        public var bytes: Int
        /// 지워도 다시 만들어진다.
        public var canClear: Bool
    }

    public var free: Int
    public var total: Int
    public var parts: [Part]
    /// 쓸 수 있는 메모리의 몫(0…1).
    public var memoryFree: Double?
    public var memory: Int?
    /// 배터리의 몫(0…1). 배터리가 없는 컴퓨터는 nil.
    public var battery: Double?
    public var isCharging: Bool

    public var used: Double { total > 0 ? Double(total - free) / Double(total) : 0 }

    public init?(_ json: JSON) {
        guard let total = json["disk"]["total"].int, total > 0 else { return nil }
        self.total = total
        free = json["disk"]["free"].int ?? 0
        parts = json["parts"].list.compactMap { p in
            guard let id = p["id"].text, let bytes = p["bytes"].int else { return nil }
            return Part(id: id, name: p["label"].line ?? id, about: p["say"].line, bytes: bytes, canClear: p["clear"].on)
        }
        memory = json["memory"]["total"].int
        if let memory, memory > 0, let free = json["memory"]["free"].int { memoryFree = Double(free) / Double(memory) }
        battery = json["battery"]["pct"].double.map { $0 / 100 }
        isCharging = json["battery"]["plugged"].on
    }
}

/// 일마다 따로 만든 작업 자리들이 쓰는 곳.
public struct SiteSpace: Readable {
    public var count: Int
    /// 사흘 넘게 안 쓴 것.
    public var old: Int
    public var bytes: Int

    public init?(_ json: JSON) {
        guard let count = json["n"].int else { return nil }
        self.count = count
        old = json["old"].int ?? 0
        bytes = Int((json["gb"].double ?? 0) * 1e9)
    }
}

/// 백업 하나.
public struct Backup: Readable, Identifiable {
    public var id: String { name }
    public let name: String
    public var made: Date?
    public var bytes: Int
    /// 왜 만들었는지("날마다", "되살리기 전").
    public var why: String?

    public init?(_ json: JSON) {
        guard let name = json["name"].text else { return nil }
        self.name = name
        made = json["at"].date
        bytes = json["size"].int ?? 0
        why = json["why"].line
    }
}

public struct BackupShelf: Readable {
    public var all: [Backup]
    /// 몇 개까지 두고 오래된 것부터 지우나.
    public var keep: Int
    public var isBusy: Bool
    /// 꺼내 둔 백업이 있다. 다시 켜면 그 기록으로 열린다.
    public var isWaiting: Bool

    public init?(_ json: JSON) {
        guard case .array = json["items"] else { return nil }
        all = json["items"].all()
        keep = json["keep"].int ?? 5
        isBusy = json["busy"].on
        isWaiting = json["waiting"].on
    }
}

// MARK: - 문제와 알리기

/// 지금 어떤지 살핀 것.
public struct Checkup: Readable {
    public var text: String
    public var problems: [Problem]

    public init?(_ json: JSON) {
        guard case .array = json["problems"] else { return nil }
        text = json["text"].text ?? ""
        problems = json["problems"].all()
    }
}

/// 보낼 글. 덩어리마다 뺄 수 있다.
public struct ReportDraft: Readable {
    public struct Part: Sendable, Equatable, Identifiable {
        public let id: String
        public var title: String
        public var text: String
        public var isSent: Bool
    }

    public var parts: [Part]
    /// 누르면 이 글이 적힌 새 글 화면이 열린다. 올리는 것은 사람이 한다.
    public var url: URL?

    public init?(_ json: JSON) {
        guard case .array = json["parts"] else { return nil }
        parts = json["parts"].list.compactMap { p in
            guard let id = p["id"].text, let text = p["text"].text else { return nil }
            return Part(id: id, title: p["title"].text ?? id, text: text, isSent: p["send"].on)
        }
        url = json["url"].text.flatMap(URL.init)
    }
}

// MARK: - 다른 컴퓨터

/// 붙여 둔 다른 컴퓨터의 plop.
public struct Peer: Readable, Identifiable {
    public var id: String { name }
    public var name: String
    public var isOn: Bool
    public var running: Int
    public var turns: Int
    public var fault: String?

    public init?(_ json: JSON) {
        guard let name = json["name"].text else { return nil }
        self.name = name
        isOn = json["online"].on
        running = json["running"].int ?? 0
        turns = json["me"].int ?? 0
        fault = json["error"].line
    }
}

/// 그 컴퓨터들의 내 차례와 새 결과.
public struct PeerItem: Readable, Identifiable {
    public var id: String { "\(computer)#\(thread ?? 0)#\(title)" }
    public var computer: String
    public var title: String
    public var line: String?
    public var thread: Int?
    /// 지금 쓰는 컴퓨터의 것이면 바로 열 수 있다.
    public var isHere: Bool
    public var isTurn: Bool

    public init?(_ json: JSON) {
        guard let computer = json["mac"].text, let title = json["title"].line else { return nil }
        self.computer = computer
        self.title = title
        line = json["sub"].line
        thread = json["id"].ref
        isHere = json["here"].on
        isTurn = json["phase"].text == "me"
    }
}
