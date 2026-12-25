import Foundation

/// 스레드를 열면 위에서 아래로 이어지는 것 하나.
public enum Item: Sendable, Equatable, Identifiable {
    /// 날이 바뀐 자리.
    case day(String)
    case said(Said)
    case work(Work)
    case step(Run)
    case result(Finish)
    case answered(Answered)
    case moved(to: Int, title: String?, at: Date?)
    case race(Race)

    /// 내 말이나 plop 의 답.
    public struct Said: Sendable, Equatable {
        /// 대화에 적힌 말의 번호. 일에만 적힌 말이면 nil.
        public var id: Int?
        /// 그 말에서 시작한 일. 일에만 적힌 말이면 `id` 없이 이것만 있다.
        public var job: Int?
        public var isMine: Bool
        public var text: String
        /// 답하려고 앞에 붙인 말.
        public var quote: String?
        public var at: Date?
        public var isDone: Bool
        public var hasFailed: Bool
        public var worker: Worker?
        public var media: [Show]
        public var memo: Int?
        /// 다른 스레드로 옮겨 간 말이면 그 스레드.
        public var movedTo: Int?
        public var movedTitle: String?
        public var movedProject: String?
        /// 답이 아니라 알리는 말(되돌린 자리). 흐린 한 줄로 그린다.
        public var isNote: Bool
    }

    /// 새로 맡긴 일.
    public struct Work: Sendable, Equatable {
        public var job: Int
        public var title: String
        public var asked: String?
        public var phase: Mark
        public var at: Date?
        public var worker: Worker?
        public var steps: [Step]
        public var now: String?
        /// 맡겨 두었지만 아직 시작하지 않았다.
        public var isQueued = false
    }

    /// 지금 도는 차례. 끝나면 같은 자리에서 결과로 바뀐다.
    public struct Run: Sendable, Equatable {
        public var job: Int
        public var round: Int
        public var title: String
        public var state: Step.State
        public var at: Date?
        public var took: Int?
        public var now: String?
        public var sum: String?
        public var worker: Worker?
        public var steps: [Step]
        public var hasFailed: Bool
        /// 내 답을 기다리느라 멈춰 있다. 도는 고리 대신 내 차례 점을 찍는다.
        public var isWaiting: Bool
        /// 아직 시작하지 않고 차례를 기다린다.
        public var isQueued: Bool { state == .ahead && !isWaiting && !hasFailed }
    }

    /// 내가 답한 것.
    public struct Answered: Sendable, Equatable {
        public var ref: String
        public var question: String
        public var answer: String?
        public var at: Date?
    }

    /// 자리를 지키는 이름. 도는 걸음과 그 결과가 같은 이름이라 카드가 이어서 바뀐다.
    public var id: String {
        switch self {
        case .day(let name): "day:\(name)"
        case .said(let s): s.name
        case .work(let w): "work:\(w.job)"
        case .step(let t): "job:\(t.job):\(t.round)"
        case .result(let r): "job:\(r.job):\(r.round)"
        case .answered(let a): "answer:\(a.ref)"
        case .moved(let to, _, _): "moved:\(to)"
        case .race(let race): "race:\(race.group)"
        }
    }

    public var at: Date? {
        switch self {
        case .day: nil
        case .moved(_, _, let at): at
        case .said(let s): s.at
        case .work(let w): w.at
        case .step(let r): r.at
        case .result(let f): f.at
        case .answered(let a): a.at
        case .race(let r): r.at
        }
    }
}

extension Item {
    init?(_ json: JSON) {
        let at = json["at"].date
        switch json["kind"].text ?? json["k"].text {
        case "talk", "relay":
            if let said = Said(json) {
                self = .said(said)
            } else {
                // 본체에 따라 간 곳만 주고 말을 적지 않기도 한다
                guard let to = json["relocated"]["thread"].ref else { return nil }
                self = .moved(to: to, title: json["relocated"]["title"].line, at: at)
            }
        case "job":
            guard let work = Work(json) else { return nil }
            self = .work(work)
        case "step":
            guard let run = Run(json) else { return nil }
            self = .step(run)
        case "result":
            guard let finish = Finish(json) else { return nil }
            self = .result(finish)
        case "answer":
            guard let q = json["q"].line ?? json["t"].line else { return nil }
            self = .answered(Answered(ref: json["ref"].text ?? q, question: q, answer: json["pick"].line, at: at))
        case "moved":
            guard let to = json["to"].ref else { return nil }
            self = .moved(to: to, title: json["to"]["title"].line, at: at)
        default: return nil
        }
    }
}

extension Item.Said {
    var name: String {
        if let id { return "talk:\(id)" }
        return (isMine ? "ask:" : "say:") + (job.map(String.init) ?? String(at?.timeIntervalSince1970 ?? 0))
    }

    init?(_ json: JSON) {
        let (id, isMine) = (json["id"].int, json["who"].text == "me")
        guard id != nil || json["text"].line != nil else { return nil }
        let (quote, text) = isMine ? Self.parts(json["text"].text ?? "") : (nil, json["text"].text ?? "")
        let gone = json["relocated"]
        self.init(
            id: id, job: json["from_job"].ref, isMine: isMine, text: text, quote: quote, at: json["at"].date, isDone: json["done"].bool ?? true,
            hasFailed: json["failed"].on, worker: Worker(json), media: json["media"].all(), memo: json["link_memo"].ref,
            movedTo: gone["thread"].ref ?? json["to_thread"].ref, movedTitle: gone["title"].line ?? json["to_thread"]["title"].line,
            movedProject: gone["project"].line ?? json["to_project"].line, isNote: json["note"].on
        )
    }

    /// 앞에 붙은 인용(`> …`)과 내가 쓴 말을 가른다.
    public static func parts(_ text: String) -> (String?, String) {
        guard text.hasPrefix("> ") else { return (nil, text) }
        let lines = text.split(separator: "\n", omittingEmptySubsequences: false)
        let quote = lines.prefix { $0.hasPrefix("> ") }.map { $0.dropFirst(2) }.joined(separator: " ")
        let rest = lines.drop { $0.hasPrefix("> ") }.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
        return rest.isEmpty ? (nil, text) : (quote, rest)
    }
}

extension Item.Work {
    init?(_ json: JSON) {
        guard let job = json["id"].int ?? json["job"].ref else { return nil }
        self.init(
            job: job, title: json["title"].line ?? say("맡긴 일"), asked: json["ask"].text, phase: Self.mark(json["status"].text),
            at: json["at"].date, worker: Worker(json), steps: Step.list(json["plan"].list.isEmpty ? json["steps"] : json["plan"]),
            now: json["now"].line, isQueued: json["status"].text == "queued")
    }

    private static func mark(_ status: String?) -> Mark {
        switch status {
        case "planning", "queued", "running": .working
        case "failed", "waiting": .mine
        default: .rest
        }
    }
}

extension Item.Run {
    init?(_ json: JSON) {
        guard let job = json["job"].ref else { return nil }
        self.init(
            job: job, round: json["round"].int ?? 0, title: json["t"].line ?? say("하는 중"), state: Step.State(json["s"].text),
            at: json["at"].date, took: json["took"].int, now: json["now"].line, sum: json["sum"].line, worker: Worker(json),
            steps: Step.list(json["plan"]), hasFailed: json["failed"].on, isWaiting: json["waits"].on)
    }
}

/// 연 스레드: 머리와 이어진 것들.
public struct Detail: Readable {
    public var chat: Chat
    public var items: [Item]
    /// 견주는 중인 일과 그 표.
    var races: [Int: Item.RaceTag] = [:]

    public init?(_ json: JSON) {
        guard let chat = Chat(json) else { return nil }
        self.chat = chat
        var seen = Set<String>()
        // 같은 이름이 둘이면 목록이 자리를 잃는다. 뒤의 것이 새것이다
        items = json["items"].list.reversed().compactMap { Item($0) }.filter { seen.insert($0.id).inserted }.reversed()
        for item in json["items"].list {
            if let tag = Item.RaceTag(item["race"]), let job = item["job"].ref ?? item["id"].int { races[job] = tag }
        }
    }
}
