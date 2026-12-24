import Foundation
import PlopData

/// 본체가 말해 준 지금의 모든 것. 칸 하나가 본체의 `/state` 한 칸이다.
///
/// 통째로 넘겨도 싸다. 달라지지 않은 목록은 같은 자리를 함께 쓰므로, 견줄 때도 안을 들여다보지 않는다.
public nonisolated struct World: Sendable, Equatable {
    public var jobs: [Job] = []
    public var asks: [Ask] = []
    public var outcomes: [Outcome] = []
    public var talk: [Talk] = []
    public var todos: [Todo] = []
    public var news: [News] = []
    public var agents: [Agent] = []
    /// 내 차례인 스레드와 하는 중인 스레드.
    public var pending: [Chat] = []
    public var running: [Chat] = []
    /// 아직 안 본 결과의 수.
    public var fresh = 0
    public var held: [Held] = []
    public var bookings: [Booking] = []
    public var usage: Usage?
    public var limit: Limit?
    public var problems: [Problem] = []
    public var firstRun: FirstRun?
    public var notice: Notice?
    public var gitHub: GitHub?
    public var memos = Memos()
    public var signals = 0
    public var depth = Depth.mid
    /// 새 일을 시작하지 않게 멈춰 두었다.
    public var isPaused = false
    /// 쓰는 칸을 막은 까닭(맡을 AI 가 없을 때).
    public var block: Block?
    public var redo: [Redo] = []
    /// 지금 이 Mac 의 화면을 보고 있는 폰.
    public var watching: [ScreenState.Watcher] = []
    /// 그 Mac 에 떠 있는 시스템의 허용 창.
    public var macAsks: [MacAsk] = []
    /// 붙여 둔 다른 컴퓨터들.
    public var peers: [Peer] = []

    public struct Memos: Sendable, Equatable {
        public var fresh = 0
        public var reading = 0
        /// plop 이 꺼내 놓고 답을 기다리는 메모. 늘 하나까지다.
        public var out: Int?
        public var updated: Date?
    }

    public struct Block: Sendable, Equatable {
        public var text: String
        public var fix: Problem.Fix?
        public var fixLabel: String?
        public var engine: String?
    }

    public init() {}

    /// 한 칸을 새로 읽는다.
    mutating func take(_ key: String, _ json: JSON) {
        switch key {
        case "jobs": put(\.jobs, json.all())
        case "asks": put(\.asks, json.all())
        case "done": put(\.outcomes, json.all())
        case "talk": put(\.talk, json.all())
        case "mine": put(\.todos, json.all())
        case "msgs": put(\.news, json.all())
        case "agents": put(\.agents, json.all())
        case "inbox":
            put(\.pending, json["pending"].all())
            put(\.running, json["running"].all())
            put(\.fresh, json["new_count"].int ?? json["new"].int ?? json["new"].list.count)
        case "held": put(\.held, json["items"].all())
        case "schedule": put(\.bookings, json.all())
        case "usage": put(\.usage, json.one())
        case "limit": put(\.limit, json.one())
        case "redo": put(\.redo, json.all())
        case "macview": put(\.watching, json["watching"].all())
        case "macask": put(\.macAsks, json.all())
        case "macs": put(\.peers, json.all())
        case "problems": put(\.problems, json.all())
        case "firstrun": put(\.firstRun, json.one())
        case "notice": put(\.notice, json.one())
        case "tools": put(\.gitHub, json["gh"].one())
        case "memos":
            put(
                \.memos,
                Memos(
                    fresh: json["fresh"].int ?? 0, reading: json["reading"].int ?? 0, out: json["out"].int, updated: json["recent_at"].date))
        case "signals": put(\.signals, json["new"].int ?? 0)
        case "report_level": put(\.depth, json.text.flatMap(Depth.init) ?? .mid)
        case "worker": put(\.isPaused, json.text == "paused")
        case "compose_block": put(\.block, Self.block(json))
        default: break
        }
    }

    /// 같은 값이면 앞의 것을 그대로 둔다. 자리가 같아야 뒤에서 견주는 일이 싸다.
    private mutating func put<T: Equatable>(_ place: WritableKeyPath<World, T>, _ new: T) {
        if self[keyPath: place] != new { self[keyPath: place] = new }
    }

    private static func block(_ json: JSON) -> Block? {
        json["say"].line.map {
            Block(
                text: $0, fix: json["action"]["do"].text.flatMap(Problem.Fix.init), fixLabel: json["action"]["label"].line,
                engine: json["action"]["id"].text)
        }
    }

    /// 내 차례의 것들. 배지, 왼쪽 메뉴, 위젯이 모두 이 목록을 센다.
    public var turns: [Turn] { Turn.all(mine: pending, others: running, asks: asks, news: news) }
}

/// 본체가 준 그대로의 칸들. 달라진 칸만 다시 읽고, 디스크에도 이대로 남긴다.
nonisolated struct Raw: Sendable {
    private(set) var fields: [String: JSON] = [:]
    private(set) var world = World()

    init() {}

    init(_ fields: [String: JSON]) {
        for (key, value) in fields { take(key, value) }
    }

    /// 앞의 것과 다르면 참.
    @discardableResult
    mutating func take(_ key: String, _ value: JSON) -> Bool {
        guard fields[key] != value else { return false }
        fields[key] = value
        world.take(key, value)
        return true
    }

    mutating func drop(_ key: String) -> Bool {
        guard fields.removeValue(forKey: key) != nil else { return false }
        world.take(key, .null)
        return true
    }

    /// 전부 새로 온 것. 없어진 칸도 비우고, 달라진 칸을 알려 준다.
    mutating func replace(_ new: [String: JSON]) -> Set<String> {
        var changed = Set<String>()
        for key in fields.keys where new[key] == nil && drop(key) { changed.insert(key) }
        for (key, value) in new where take(key, value) { changed.insert(key) }
        return changed
    }
}
