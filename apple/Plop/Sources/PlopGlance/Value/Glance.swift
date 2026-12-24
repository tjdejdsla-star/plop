import Foundation
import PlopData
import PlopStore

/// 위젯과 실시간 현황이 보이는 지금. 앱이 달라질 때마다 작게 적어 두고, 위젯은 이것만 읽는다.
public nonisolated struct Glance: Codable, Sendable, Equatable {
    /// 하는 중이거나 다음에 할 일.
    public struct Work: Codable, Sendable, Equatable, Identifiable {
        public struct Step: Codable, Sendable, Equatable {
            public enum State: String, Codable, Sendable { case ahead, now, mine, done, failed }
            public var title: String
            public var state: State
        }

        public var id: String
        public var title: String
        /// 지금 하는 것, 또는 왜 아직인지.
        public var now: String?
        public var ai: AI?
        public var steps: [Step]
        public var place: URL?
        public var project: String?
        /// 걸음을 나누지 않은 일이 어디쯤인지.
        public var stage = Self.going

        static let going = 0.55
        static let sorting = 0.25
        static let waiting = 0.08

        /// 끝난 걸음의 수.
        public var done: Int { steps.count { $0.state == .done } }
        /// 지금 하는 걸음.
        public var step: Step? { steps.first { $0.state == .now || $0.state == .mine } }
        /// 얼마나 했나.
        public var share: Double {
            guard !steps.isEmpty else { return stage }
            return min(1, max(0.04, (Double(done) + (step == nil ? 0 : 0.5)) / Double(steps.count)))
        }
    }

    /// 내 차례의 것 하나.
    public struct Ask: Codable, Sendable, Equatable, Identifiable {
        public struct Act: Codable, Sendable, Equatable, Identifiable {
            public var id: String
            public var label: String
            public var isBest: Bool
            public var call: Call
        }

        public var id: String
        /// 무엇을 바라나.
        public var text: String
        /// 어느 일인가.
        public var title: String
        public var line: String?
        public var ai: AI?
        /// 일이 멈춘 채 내 답을 기다린다. 나중에 봐도 되는 것(확인, 소식, 못 끝낸 일)은 아니다.
        public var isBlock: Bool
        /// 여기서 바로 답할 수 있는 것. 비어 있으면 열어서 답한다.
        public var acts: [Act]
        /// 확인만 하면 되는 것의 번호. 동그라미를 누르면 끝난다.
        public var check: Int?
        public var place: URL?
    }

    /// 끝난 일의 결과.
    public struct Made: Codable, Sendable, Equatable, Identifiable {
        public var id: Int
        public var title: String
        public var line: String
        public var at: Date?
        /// 본체 안의 그림 자리.
        public var picture: String?
        public var kind: String
        /// 만든 파일의 이름.
        public var file: String?
        public var isFresh: Bool
        public var place: URL?
    }

    public var works: [Work] = []
    public var nexts: [Work] = []
    /// 내 답을 기다리느라 멈춘 일.
    public var stuck: Work?
    /// 못 끝내고 멈춘 일의 수.
    public var failed = 0
    public var asks: [Ask] = []
    public var makes: [Made] = []
    /// 언제의 모습인가.
    public var at = Date.distantPast

    public init() {}
}

extension Glance {
    /// 위젯이 보이는 만큼만 추린다.
    public nonisolated init(_ world: World, at now: Date = .now) {
        at = now
        stuck = Self.stuck(world)
        failed = world.jobs.count { if case .failed = $0.phase { true } else { false } }
        let all = Self.works(world).filter { [stuck] in $0.work.id != stuck?.id }
        works = all.filter(\.isGoing).map(\.work)
        nexts = all.filter { !$0.isGoing }.map(\.work)
        asks = world.turns.map { Ask($0, world.asks) }
        makes = world.outcomes.prefix(6).map(Made.init)
    }

    /// 맨 앞의 막힌 물음이 붙잡고 있는 스레드.
    private nonisolated static func stuck(_ world: World) -> Work? {
        let turn = world.turns.first { $0.need.isBlock && $0.thread != nil }
        guard let turn, let chat = (world.pending + world.running).first(where: { $0.id == turn.thread }) else { return nil }
        return work(chat, world).work
    }

    /// 스레드 하나를 위젯이 보이는 일로. 지금 맡은 일과 그 걸음을 찾아 채운다.
    private nonisolated static func work(_ chat: Chat, _ world: World) -> (work: Work, isGoing: Bool, job: Int?) {
        let step = chat.steps.first { $0.state == .now } ?? chat.steps.last { $0.state != .done } ?? chat.steps.last
        let job = step?.job.flatMap { id in world.jobs.first { $0.id == id } }
        let walk = step.map(\.inner).flatMap { $0.isEmpty ? nil : $0 } ?? job?.steps ?? []
        let isGoing = job.map { $0.phase.isGoing } ?? (step?.state != .ahead)
        return (Work(chat, walk, ai: chat.worker ?? job?.worker?.ai ?? chat.ais.first), isGoing, job?.id)
    }

    private nonisolated static func works(_ world: World) -> [(work: Work, isGoing: Bool)] {
        var seen = Set<Int>()
        var all: [(Work, Bool)] = []
        for chat in world.running {
            let one = work(chat, world)
            if let job = one.job { seen.insert(job) }
            all.append((one.work, one.isGoing))
        }
        // 스레드 없이 도는 일도 있다. 내 답을 기다리는 일은 내 차례에 있다
        for job in world.jobs where !seen.contains(job.id) {
            switch job.phase {
            case .working(let now): all.append((Work(job, now), true))
            case .sorting: all.append((Work(job, say("준비하는 중"), stage: Work.sorting), false))
            case .waiting(let why): all.append((Work(job, why, stage: Work.waiting), false))
            default: break
            }
        }
        return all
    }

    /// 새로 고쳐 보일 만큼 달라졌나. 지금 하는 것의 글은 초마다 바뀔 수 있어 세지 않는다.
    public nonisolated func looks(like other: Glance) -> Bool {
        func bones(_ glance: Glance) -> Glance {
            var bare = glance
            bare.at = .distantPast
            bare.stuck?.now = nil
            for i in bare.works.indices { bare.works[i].now = nil }
            for i in bare.nexts.indices { bare.nexts[i].now = nil }
            return bare
        }
        return bones(self) == bones(other)
    }
}

extension Need {
    /// 일이 멈춘 채 내 답을 기다린다.
    fileprivate nonisolated var isBlock: Bool { kind == .ask || kind == .pick }
}

extension Job.Phase {
    fileprivate nonisolated var isGoing: Bool { if case .working = self { true } else { false } }
}

extension Glance.Work {
    fileprivate nonisolated init(_ chat: Chat, _ steps: [PlopData.Step], ai: AI?) {
        self.init(id: "thread.\(chat.id)", title: chat.title, now: chat.now ?? chat.line, ai: ai, steps: Self.walk(steps), place: URL(string: "plop://thread/\(chat.id)"), project: chat.project)
    }

    fileprivate nonisolated init(_ job: Job, _ now: String?, stage: Double = Self.going) {
        self.init(
            id: "job.\(job.id)", title: job.title, now: now, ai: job.worker?.ai, steps: Self.walk(job.steps), place: URL(string: "plop://job/\(job.id)"),
            project: job.project, stage: stage)
    }

    private nonisolated static func walk(_ steps: [PlopData.Step]) -> [Step] {
        steps.prefix(12).map { step in
            let state: Step.State =
                switch step.state {
                case .ahead: .ahead
                case .now: .now
                case .mine: .mine
                case .done: .done
                case .failed: .failed
                }
            return Step(title: step.title, state: state)
        }
    }
}

extension Glance.Ask {
    fileprivate nonisolated init(_ turn: Turn, _ asks: [PlopData.Ask]) {
        let need = turn.need
        let kind = need.ask.flatMap { id in asks.first { $0.id == id }?.kind }
        self.init(
            id: turn.id, text: need.text, title: turn.title, line: need.line, ai: turn.ai, isBlock: need.isBlock,
            acts: Self.acts(need, kind),
            check: need.kind == .check ? need.check : nil, place: turn.thread.flatMap { URL(string: "plop://thread/\($0)") } ?? URL(string: "plop://turns"))
    }

    /// 읽지 않고 누르면 곤란한 것(중요한 일, 열쇠, 올리기, 고르기, Mac 앞에서 할 일)은 단추를 주지 않는다.
    private nonisolated static func acts(_ need: Need, _ kind: PlopData.Ask.Kind?) -> [Act] {
        guard need.kind == .ask, !need.isChoice, need.hold == nil, kind == nil || kind == .allow else { return [] }
        let order = ["deny", "no", "once", "allow"]
        let acts: [Act] = need.acts.compactMap { act in
            guard order.contains(act.id), act.delay == nil, case .call(let call) = act.move else { return nil }
            return Act(id: act.id, label: act.label, isBest: act.id == need.main?.id, call: call)
        }
        // 거절만 남으면 물음이 기운다. 다른 답은 읽고 해야 하는 것이니 열어서 고른다
        guard acts.contains(where: { $0.id == "allow" || $0.id == "once" }) else { return [] }
        return acts.sorted { (order.firstIndex(of: $0.id) ?? 0) < (order.firstIndex(of: $1.id) ?? 0) }
    }
}

extension Glance.Made {
    fileprivate nonisolated init(_ outcome: Outcome) {
        let show = outcome.shows.first
        let picture = outcome.thumb ?? show.flatMap { $0.thumb ?? ($0.kind == .image ? $0.media : $0.after) }
        self.init(
            id: outcome.id, title: outcome.title, line: outcome.line, at: outcome.at, picture: picture?.path, kind: (outcome.file?.kind ?? show?.kind)?.rawValue ?? "", file: outcome.file?.name,
            isFresh: outcome.isFresh, place: outcome.job.flatMap { URL(string: "plop://result/\($0)") } ?? URL(string: "plop://record"))
    }
}
