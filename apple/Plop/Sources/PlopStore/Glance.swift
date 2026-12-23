import Foundation
import PlopData

/// 메뉴 막대와 노치가 보여 주는 한눈: 내 차례의 수와 지금 하는 일 하나.
public nonisolated struct Glance: Sendable, Equatable {
    /// 하는 중인 스레드 하나.
    public struct Going: Sendable, Equatable, Identifiable {
        public let id: Int
        public var title: String
        /// 지금 하는 걸음.
        public var now: String?
        public var ai: AI?
        /// 몇 걸음 가운데 몇째를 하나. 걸음이 하나뿐이면 말할 것이 없다.
        public var step: Int?
        public var steps: Int

        /// "2/5"
        public var count: String? { step.map { "\($0)/\(steps)" } }
        /// 끝낸 만큼.
        public var share: Double? { step.map { Double($0 - 1) / Double(steps) } }
    }

    public var turns = 0
    /// 하는 중인 것들. 움직이는 것이 앞에 온다.
    public var going: [Going] = []
    public var isPaused = false

    public init() {}

    /// 메뉴 막대의 물방울 옆에 놓는 짧은 글. 쉬는 중이면 물방울만.
    public var sign: String? {
        if turns > 0 { return String(turns) }
        guard let first = going.first else { return nil }
        return first.count ?? say("하는 중")
    }
}

nonisolated extension Glance {
    init(running: [Chat], turns: Int, isPaused: Bool) {
        self.turns = turns
        self.isPaused = isPaused
        going = running.filter { $0.mark != .mine }.map(Going.init)
    }
}

private nonisolated extension Glance.Going {
    init(_ chat: Chat) {
        id = chat.id
        title = chat.title
        now = chat.now
        let all = chat.steps.flatMap { $0.inner.isEmpty ? [$0] : $0.inner }
        let at = all.firstIndex { $0.state == .now }
        ai = chat.worker ?? at.flatMap { all[$0].worker?.ai } ?? chat.ais.first
        steps = all.count
        step = all.count > 1 ? at.map { $0 + 1 } : nil
    }
}

extension Plop {
    public var glance: Glance { Glance(running: threads.running, turns: work.count, isPaused: work.isPaused) }
}

/// 노치가 지금 무엇을 보일지. 때를 밖에서 받으므로 기다리지 않고 시험한다.
public nonisolated struct Islet: Sendable, Equatable {
    public enum Face: Sendable, Equatable {
        case none, turns(Int), going(Glance.Going), ended(String)
    }

    public private(set) var face = Face.none
    /// "끝남"이 사라질 때.
    public private(set) var ends: Date?
    /// "지금만 숨기기"를 누른 때의 모습. 달라지면 다시 보인다.
    private var hidden: Glance?
    private var last = Glance()
    /// 끝난 것을 보이는 시간.
    public static let after = 6.0

    public init() {}

    public mutating func see(_ glance: Glance, now: Date) {
        defer { last = glance }
        if let hidden, hidden.turns == glance.turns, hidden.going.map(\.id) == glance.going.map(\.id) { return face = .none }
        hidden = nil
        if glance.turns > 0 {
            (face, ends) = (.turns(glance.turns), nil)
        } else if let first = glance.going.first {
            (face, ends) = (.going(first), nil)
        } else if let done = last.going.first, last.turns == 0 {
            // 멈춘 것도 여기로 온다. 무엇이 되었는지는 결과에 있으니 이름만 보인다
            (face, ends) = (.ended(done.title), now.addingTimeInterval(Self.after))
        } else if let ends, now < ends {
            return
        } else {
            (face, ends) = (.none, nil)
        }
    }

    public mutating func hide() { (hidden, face, ends) = (last, .none, nil) }
}
