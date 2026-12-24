import Foundation
import Observation
import PlopData

/// 홈: 오간 말과 쓰는 칸.
@Observable public final class Home {
    /// 위에서 아래로 그대로 그린다.
    public enum Row: Identifiable, Equatable {
        case day(String)
        case talk(Talk)
        case sending(Sending)

        public var id: String {
            switch self {
            case .day(let name): "day:\(name)"
            case .talk(let t): "talk:\(t.id)"
            case .sending(let s): "line:\(s.id)"
            }
        }
    }

    public private(set) var rows: [Row] = []
    /// 가장 최근의 답. 물방울이 이것을 말한다.
    public private(set) var reply: Talk?
    /// 아직 쓰는 중인 답. 멈출 수 있다.
    public var answering: Int? { reply.flatMap { $0.isDone ? nil : $0.id } }
    /// AI 가 답을 고민하는 중(아직 한 글자도 오지 않았다).
    public private(set) var isThinking = false
    public private(set) var held: [Held] = []
    /// 쓰는 칸을 막은 까닭.
    public private(set) var block: World.Block?
    public private(set) var firstRun: FirstRun?
    public private(set) var problems: [Problem] = []

    /// 본체에 앞의 말이 더 있다. 아직 물어보지 않았으면 최근 말이 예순 개 찼을 때 있는 것으로 친다.
    public private(set) var hasOlder = false

    @ObservationIgnored private var talk: [Talk] = []
    /// `talk` 보다 앞의 말. "지난 대화"를 끝까지 넘겨 볼 때만 채운다.
    @ObservationIgnored private var older: [Talk] = []
    @ObservationIgnored private var isOlderLeft: Bool?
    @ObservationIgnored private var sending: [Sending] = []

    init() {}

    func take(_ world: World, sending: [Sending]) {
        let lines = sending.filter { $0.line.thread == nil && $0.line.project == nil }
        if talk != world.talk || self.sending != lines {
            // 새 말이 와서 최근 목록 밖으로 밀려난 것은 넘겨 둔 것의 뒤에 잇는다
            if !older.isEmpty, let edge = world.talk.first?.id { older += talk.filter { $0.id < edge } }
            talk = world.talk
            self.sending = lines
            let left = isOlderLeft ?? (talk.count >= 60)
            if hasOlder != left { hasOlder = left }
            let new = Self.rows(older + talk, lines)
            if rows != new { rows = new }
            let last = talk.last { $0.kind == .plop }
            if reply != last { reply = last }
            let waits = last?.isThinking == true || lines.contains { $0.state == .going }
            if isThinking != waits { isThinking = waits }
        }
        if held != world.held { held = world.held }
        if block != world.block { block = world.block }
        if firstRun != world.firstRun { firstRun = world.firstRun }
        if problems != world.problems { problems = world.problems }
    }

    /// 말로 답하지 않고 일이 되면 고민하는 점을 바로 거둔다.
    func hear(_ route: Route) {
        if route.to == .work, isThinking { isThinking = false }
    }

    /// 날이 바뀌는 자리에만 날짜를 끼운다.
    static func rows(_ talk: [Talk], _ sending: [Sending]) -> [Row] {
        var out: [Row] = []
        out.reserveCapacity(talk.count + sending.count + 4)
        var line = DayLine()
        for t in talk {
            if let day = line.turn(to: t.at) { out.append(.day(day)) }
            out.append(.talk(t))
        }
        return out + sending.map(Row.sending)
    }

    func turnDay() { rows = Self.rows(older + talk, sending) }

    /// 가장 앞에 있는 말의 번호.
    var first: Int? { (older.first ?? talk.first)?.id }

    func add(older page: OlderTalk) {
        let known = Set((older + talk).map(\.id))
        older = page.list.filter { !known.contains($0.id) } + older
        isOlderLeft = page.hasMore && !page.list.isEmpty
        hasOlder = isOlderLeft ?? false
        turnDay()
    }
}

extension Plop {
    /// 처음 해 볼 것이 떠 있는 동안, 가장 먼저 끝난 일이 걸린 때. 맨 처음 한 번만 얼마나 빨리 끝났는지 알린다.
    public func firstTime(of job: Int?) -> String? {
        guard let job, let first = home.firstRun, !first.tasks.isEmpty, first.done.contains(.send) else { return nil }
        let earliest = work.outcomes.filter { $0.took != nil && $0.job != nil }.min { ($0.job ?? 0) < ($1.job ?? 0) }
        guard earliest?.job == job, let took = earliest?.took, took > 0 else { return nil }
        return say("\(Moment.exact(took)) 걸렸어요")
    }
}
