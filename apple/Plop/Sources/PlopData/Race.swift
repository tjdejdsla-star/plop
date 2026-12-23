import Foundation

extension Item {
    /// 같은 일을 여러 AI 가 따로 하는 중. 다 끝날 때까지 한 카드에 AI 마다 한 줄이다.
    public struct Race: Sendable, Equatable {
        public struct Lane: Sendable, Equatable, Identifiable {
            public enum State: Sendable, Hashable { case waiting, going, mine, done, failed }

            public var job: Int
            public var name: String
            public var ai: AI?
            public var state: State
            /// 지금 하는 것이나 낸 결과의 한 줄.
            public var line: String?
            public var id: Int { job }
            public var isOver: Bool { state == .done || state == .failed }
        }

        public var group: String
        public var title: String
        public var at: Date?
        public var lanes: [Lane]
        /// 아직 끝나지 않은 일들.
        public var going: [Int] { lanes.filter { !$0.isOver }.map(\.job) }
    }

    /// 본체가 견주기의 일에 단 표.
    struct RaceTag: Sendable, Equatable {
        var group: String
        var name: String
        var ai: AI?

        init?(_ json: JSON) {
            guard let group = json["group"].text else { return nil }
            self.group = group
            ai = AI(engine: json["engine"].text)
            name = json["label"].line ?? ai?.name ?? ""
        }
    }
}

extension Detail {
    /// 견주는 일들을 처음 것이 있던 자리에 한 카드로 모은다.
    public func gather(_ items: [Item]) -> [Item] {
        guard !races.isEmpty else { return items }
        var out: [Item] = []
        var places: [String: Int] = [:]
        for item in items {
            guard let (job, lane) = item.lane, let tag = races[job] else {
                out.append(item)
                continue
            }
            let new = Item.Race.Lane(job: job, name: tag.name, ai: tag.ai, state: lane.state, line: lane.line)
            if let place = places[tag.group], case .race(var race) = out[place] {
                if let i = race.lanes.firstIndex(where: { $0.job == job }) { race.lanes[i] = new } else { race.lanes.append(new) }
                race.lanes.sort { $0.job < $1.job }
                out[place] = .race(race)
            } else {
                places[tag.group] = out.count
                out.append(.race(Item.Race(group: tag.group, title: lane.title, at: item.at, lanes: [new])))
            }
        }
        // "따로 맡겼어요" 라는 답이 먼저, 그 아래에 도는 카드
        for place in places.values where place + 1 < out.count {
            if case .said(let said) = out[place + 1], !said.isMine { out.swapAt(place, place + 1) }
        }
        return out
    }
}

private extension Item {
    var lane: (job: Int, face: (title: String, state: Race.Lane.State, line: String?))? {
        switch self {
        case .work(let work):
            let state: Race.Lane.State =
                switch work.phase {
                case .working: .going
                case .mine: .mine
                case .fresh, .rest: .waiting
                }
            return (work.job, (work.title, state, work.now))
        case .step(let run):
            let state: Race.Lane.State = run.hasFailed || run.state == .failed ? .failed : run.isWaiting || run.state == .mine ? .mine : .going
            return (run.job, (run.title, state, run.now ?? run.sum ?? run.steps.first { $0.state == .now }?.title))
        case .result(let finish): return (finish.job, (finish.title ?? "", .done, finish.head))
        default: return nil
        }
    }
}
