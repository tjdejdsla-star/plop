import Foundation

/// 작업실의 줄 하나.
public struct Bench: Readable, Identifiable {
    /// 늘어놓는 차례. 위에 있을수록 지금 볼 것이다.
    public enum Phase: Int, Sendable, Hashable, CaseIterable, Comparable {
        case mine, working, fresh, waiting, done, later

        init(_ said: String?) {
            self =
                switch said {
                case "me": .mine
                case "run": .working
                case "new": .fresh
                case "wait": .waiting
                case "later": .later
                default: .done
                }
        }

        public static func < (a: Self, b: Self) -> Bool { a.rawValue < b.rawValue }

        public var mark: Mark {
            switch self {
            case .mine: .mine
            case .working: .working
            case .fresh: .fresh
            case .waiting, .done, .later: .rest
            }
        }

        public var name: String {
            switch self {
            case .mine: say("내 차례")
            case .working: say("하는 중")
            case .fresh: say("새 결과")
            case .waiting: say("기다리는 중")
            case .done: say("끝남")
            case .later: say("나중에")
            }
        }
    }

    public let id: Int
    public var title: String
    public var project: String?
    public var phase: Phase
    public var line: String?
    public var updated: Date?
    public var isPinned: Bool
    public var worker: Worker?
    /// 쓰다 만 말. 다른 기기에서 이어 쓴다.
    public var draft: String
    /// 쓰다 만 말의 판. 보낼 때 함께 보내야 다른 기기의 것을 덮지 않는다.
    public var rev: Int
    /// 보낸 말이 앞의 답을 기다리고 있다.
    public var isQueued: Bool
    public var need: Need?
    public var job: Int?

    public init?(_ json: JSON) {
        guard let id = json["id"].int else { return nil }
        self.id = id
        title = json["title"].line ?? say("새 스레드")
        project = json["project"].text
        phase = Phase(json["phase"].text)
        line = json["sub"].line
        updated = json["updated"].date
        isPinned = json["pinned"].on
        worker = Worker(json)
        draft = json["draft"].text ?? ""
        rev = json["rev"].int ?? 0
        isQueued = json["queued"].on
        need = json["need"].one()
        job = json["job"].ref
    }

    /// 고정한 것, 급한 것, 새것 차례. 셋이 다 같으면 번호로 정해서 줄이 저 혼자 뒤바뀌지 않는다.
    public static func before(_ a: Self, _ b: Self) -> Bool {
        if a.isPinned != b.isPinned { return a.isPinned }
        if a.phase != b.phase { return a.phase < b.phase }
        let (old, new) = (a.updated ?? .distantPast, b.updated ?? .distantPast)
        return old == new ? a.id > b.id : old > new
    }

    public enum Group: String, Sendable, Hashable, CaseIterable { case none, project, phase }

    /// 묶음 하나. 이름이 비어 있으면 머리 없이 보인다.
    public struct Pile: Sendable, Equatable, Identifiable {
        public var name: String
        public var rows: [Bench]
        public var id: String { name }
    }

    public static func piles(_ rows: [Bench], by group: Group) -> [Pile] {
        let rows = rows.sorted(by: before)
        let loose = say("프로젝트 없음")
        switch group {
        case .none:
            return rows.isEmpty ? [] : [Pile(name: "", rows: rows)]
        case .phase:
            return Phase.allCases.compactMap { phase in
                let mine = rows.filter { $0.phase == phase }
                return mine.isEmpty ? nil : Pile(name: phase.name, rows: mine)
            }
        case .project:
            var order: [String] = []
            var by: [String: [Bench]] = [:]
            for row in rows {
                let name = row.project ?? loose
                if by[name] == nil { order.append(name) }
                by[name, default: []].append(row)
            }
            // 프로젝트가 없는 것은 늘 맨 아래
            order.sort { a, b in a != loose && b == loose }
            return order.map { Pile(name: $0, rows: by[$0] ?? []) }
        }
    }
}

/// 내 차례의 것 하나. 배지, 왼쪽 메뉴, 위젯이 모두 이 목록의 길이를 센다.
public enum Turn: Sendable, Equatable, Identifiable {
    case thread(Chat)
    case ask(Ask)
    case message(News)

    public var id: String {
        switch self {
        case .thread(let c): "thread:\(c.id)"
        case .ask(let a): "ask:\(a.id)"
        case .message(let m): "news:\(m.id)"
        }
    }

    /// 스레드가 이미 들고 있는 물음은 따로 세지 않는다. 한 가지를 두 번 답하게 하지 않으려고.
    public static func all(threads: [Chat], asks: [Ask], news: [News]) -> [Turn] {
        let open = threads.filter { $0.need != nil || $0.mark == .mine }
        let held = Set(open.compactMap { $0.need?.ask })
        let places = Set(open.map(\.id))
        let jobs = Set(asks.filter { held.contains($0.id) }.compactMap(\.job))
        let loose = asks.filter { ask in
            if held.contains(ask.id) { return false }
            if let thread = ask.thread { return !places.contains(thread) }
            // 스레드 번호가 없는 본체라면, 같은 일의 다른 물음이 스레드에 보일 때 그 뒤에 숨는다
            return ask.job.map { !jobs.contains($0) } ?? true
        }
        return open.map(Turn.thread) + loose.map(Turn.ask) + news.filter(\.isWaiting).map(Turn.message)
    }
}
