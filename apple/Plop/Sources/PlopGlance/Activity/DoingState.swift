import Foundation
import PlopData

/// 실시간 현황이 보이는 것. 일이 여럿이어도 현황은 하나다.
public nonisolated struct DoingState: Codable, Hashable, Sendable {
    public enum Phase: String, Codable, Sendable { case working, asking, done }

    public struct Act: Codable, Hashable, Sendable, Identifiable {
        public var id: String
        public var label: String
        public var isBest: Bool
    }

    public var phase = Phase.working
    /// 하는 일의 이름, 내 차례면 물음.
    public var title = ""
    /// 지금 걸음, 내 차례면 어느 일인지.
    public var line: String?
    public var ai: AI?
    public var done = 0
    public var steps = 0
    /// 하는 중인 일과 내 차례의 수.
    public var works = 0
    public var turns = 0
    /// 여기서 바로 답할 수 있는 물음.
    public var ask: String?
    public var acts: [Act] = []

    public init() {}

    /// 하는 중인 일도, 멈춘 채 답을 기다리는 일도 없으면 nil. 쌓아 둔 확인거리 때문에 현황이 남아 있지는 않는다.
    public init?(_ glance: Glance) {
        (works, turns) = (glance.works.count + (glance.stuck == nil ? 0 : 1), glance.asks.count)
        // 막힌 일의 물음은 하는 중인 일보다 급하다
        if let ask = glance.asks.first(where: \.isBlock) {
            (phase, title, line, ai) = (.asking, ask.text, ask.title, ask.ai)
            (self.ask, acts) = (ask.id, ask.acts.map { Act(id: $0.id, label: $0.label, isBest: $0.isBest) })
        } else if let work = glance.works.first {
            (title, line, ai) = (work.title, work.now ?? work.step?.title, work.ai)
        } else {
            return nil
        }
        if let work = glance.works.first { (done, steps) = (work.done, work.steps.count) }
    }

    /// 다 끝났을 때의 모습. 하던 일의 이름을 말한다. 물음이 떠 있었으면 그 일의 이름이다.
    public static func over(after last: DoingState) -> DoingState {
        let name = last.phase == .asking ? last.line ?? last.title : last.title
        var state = DoingState()
        state.phase = .done
        state.title = name.isEmpty ? say("일을 마쳤어요") : name
        return state
    }

    /// 밀어 넣은 소식에 빠진 칸이 있어도 읽는다. 하나라도 못 읽으면 iOS 가 그 소식을 버린다.
    public init(from decoder: any Decoder) throws {
        let box = try decoder.container(keyedBy: CodingKeys.self)
        phase = (try? box.decode(Phase.self, forKey: .phase)) ?? .working
        title = (try? box.decode(String.self, forKey: .title)) ?? ""
        line = try? box.decode(String.self, forKey: .line)
        ai = try? box.decode(AI.self, forKey: .ai)
        done = (try? box.decode(Int.self, forKey: .done)) ?? 0
        steps = (try? box.decode(Int.self, forKey: .steps)) ?? 0
        works = (try? box.decode(Int.self, forKey: .works)) ?? 0
        turns = (try? box.decode(Int.self, forKey: .turns)) ?? 0
        ask = try? box.decode(String.self, forKey: .ask)
        acts = (try? box.decode([Act].self, forKey: .acts)) ?? []
    }

    /// 하는 중일 때 옆에 적는 셈.
    var tally: String? {
        let parts = [turns > 0 ? say("내 차례 \(turns)") : nil, works > 1 ? say("하는 중 \(works)") : nil].compactMap(\.self)
        return phase == .working && !parts.isEmpty ? parts.joined(separator: " · ") : nil
    }

    /// 막대의 길이. 지금 하는 걸음까지 찬다.
    var share: Double { steps > 0 ? Double(min(done + 1, steps)) / Double(steps) : 0 }
}
