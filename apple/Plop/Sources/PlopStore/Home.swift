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
    /// AI 가 답을 고민하는 중(아직 한 글자도 오지 않았다).
    public private(set) var isThinking = false
    public private(set) var held: [Held] = []
    /// 쓰는 칸을 막은 까닭.
    public private(set) var block: World.Block?
    public private(set) var firstRun: FirstRun?
    public private(set) var problems: [Problem] = []

    @ObservationIgnored private var talk: [Talk] = []
    @ObservationIgnored private var sending: [Sending] = []

    init() {}

    func take(_ world: World, sending: [Sending]) {
        let lines = sending.filter { $0.line.thread == nil && $0.line.project == nil }
        if talk != world.talk || self.sending != lines {
            talk = world.talk
            self.sending = lines
            let new = Self.rows(talk, lines)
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
        if route.isWork, isThinking { isThinking = false }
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

    func turnDay() { rows = Self.rows(talk, sending) }
}
