import Foundation
import Observation
import PlopData

/// 방금 보낸 말이 간 곳을 바꾸라고 잠깐 보이는 것.
public struct Offer: Equatable, Sendable {
    public enum Turn: Hashable, Sendable {
        /// 일이 됐다. 말로 답하게 바꿀 수 있다.
        case answer(job: Int)
        /// 답이 달렸다. 일로 바꿀 수 있다.
        case work(talk: Int)
    }

    public let turn: Turn
    /// 답이 아직 한 글자도 오지 않아 먼저 보인다.
    public var isEarly = false
    let line: String
}

/// 홈에서 보낸 말이 어디로 갔는지, 그리고 바꾸기 단추가 언제 보이고 사라지는지.
@Observable public final class Sorting {
    /// 일이 된 말 하나.
    public struct Parts: Equatable, Sendable {
        let line: String
        public let jobs: [Int]
    }

    public private(set) var offer: Offer?
    /// 대화인지 일인지 본체가 아직 정하는 중.
    public private(set) var isUndecided = false
    /// 가장 최근에 보낸 말이 나뉜 일들.
    public private(set) var parts: Parts?
    /// 보내지 못할 때마다 는다.
    public private(set) var failures = 0
    /// 바꾸기 단추를 놓을 줄이나 답이 보이는 것들. 첫 화면이 알린다. 여기에 없으면 쓰는 칸 위에 뜬다.
    public var seats: Set<Offer.Turn> = []
    /// 손이 닿아 있는 동안은 사라지지 않는다.
    @ObservationIgnored public var isHeld = false
    /// 물방울이 하던 것을 마쳤나. 첫 화면이 알린다.
    @ObservationIgnored public var isSettled: () -> Bool = { true }

    @ObservationIgnored private let home: Home
    @ObservationIgnored private var clock: Task<Void, Never>?
    @ObservationIgnored private var waiting: (reply: Int, line: String)?
    /// 보낸 말의 답보다 먼저 온 소식.
    @ObservationIgnored private var early: [Int: Route] = [:]

    init(_ home: Home) { self.home = home }

    /// 첫 화면에 그 줄이나 답이 보인다.
    public var isSeated: Bool { offer.map { seats.contains($0.turn) } ?? false }

    func sent() {
        close()
        waiting = nil
        if isUndecided { isUndecided = false }
    }

    func failed() { failures += 1 }

    func took(_ line: String, _ sent: Sent) {
        self.sent()
        guard let route = sent.route else { return }
        let jobs = sent.parts.map(\.job)
        if !jobs.isEmpty { parts = Parts(line: line, jobs: jobs) }
        if route.to == .work, jobs.count == 1 { show(.answer(job: jobs[0]), line) }
        guard route.to == .pending, let reply = route.reply else { return }
        if let known = early.removeValue(forKey: reply) { return settle(known, line) }
        waiting = (reply, line)
        isUndecided = true
    }

    func hear(_ route: Route) {
        guard let reply = route.reply else { return }
        guard let now = waiting, now.reply == reply else {
            if early.count > 20 { early = [:] }
            return early[reply] = route
        }
        waiting = nil
        isUndecided = false
        settle(route, now.line)
    }

    func close() {
        clock?.cancel()
        isHeld = false
        if offer != nil { offer = nil }
    }

    private func settle(_ route: Route, _ line: String) {
        if !route.jobs.isEmpty { parts = Parts(line: line, jobs: route.jobs) }
        switch route.to {
        case .talk: if let reply = route.reply { watch(reply, line) }
        case .work: if route.jobs.count == 1 { show(.answer(job: route.jobs[0]), line) }
        case .both, .pending, .other: break
        }
    }

    // MARK: 보이고 사라지기

    private func show(_ turn: Offer.Turn, _ line: String) {
        clock?.cancel()
        clock = Task { [weak self] in
            await self?.calm()
            try? await Task.sleep(for: .milliseconds(300))
            await self?.stay(Offer(turn: turn, line: line))
        }
    }

    /// 답이 달린 말: 한동안 조용하면 먼저 보이고, 글이 오는 동안 숨었다가, 다 오면 다시 보인다.
    private func watch(_ reply: Int, _ line: String) {
        clock?.cancel()
        clock = Task { [weak self] in
            await self?.calm()
            let start = ContinuousClock.now
            var last = "", still = start
            while !Task.isCancelled, let self, start.duration(to: .now) < .seconds(180) {
                let talk = home.talk(reply), text = talk?.text ?? ""
                if text != last { (last, still) = (text, .now) }
                if talk?.isDone == true, still.duration(to: .now) > .milliseconds(550) { return await stay(Offer(turn: .work(talk: reply), line: line)) }
                let waits = text.isEmpty && talk?.isDone != true && start.duration(to: .now) > .milliseconds(1500)
                if waits, offer == nil { offer = Offer(turn: .work(talk: reply), isEarly: true, line: line) }
                if !waits, offer != nil, !isHeld { offer = nil }
                try? await Task.sleep(for: .milliseconds(100))
            }
            if !Task.isCancelled { self?.offer = nil }
        }
    }

    /// 답 아래에 보이면 그 답이 있는 동안, 아니면 4초.
    private func stay(_ new: Offer) async {
        guard !Task.isCancelled else { return }
        offer = new
        let start = ContinuousClock.now
        var hasSat = false
        while !Task.isCancelled {
            try? await Task.sleep(for: .milliseconds(150))
            let age = start.duration(to: .now)
            if case .work = new.turn, seats.contains(new.turn) { hasSat = true }
            let isOver = hasSat ? !seats.contains(new.turn) || age > .seconds(120) : age > .seconds(4)
            if isOver, !isHeld { break }
        }
        if !Task.isCancelled { offer = nil }
    }

    /// 글이 물방울에 다 스미고 방울이 줄에 앉을 때까지.
    private func calm() async {
        try? await Task.sleep(for: .milliseconds(400))
        for _ in 0..<100 where !Task.isCancelled && !isSettled() { try? await Task.sleep(for: .milliseconds(100)) }
    }
}

extension Plop {
    /// 간 곳을 바꾼다. 일로 갔던 말의 답은 여기서 물은 말의 답이 된다.
    public func take(_ offer: Offer) {
        sorting.close()
        let call = switch offer.turn {
        case .answer(let job): API.answer(job: job)
        case .work(let talk): API.work(talk: talk)
        }
        Task {
            do throws(Fault) {
                if let reply = try await wire.ask(call).reply { replies[offer.line] = reply }
            } catch { tell(error.isPassing ? say("옮기지 못했어요") : error.line, .fault) }
        }
    }

    /// 여러 번 한 부탁이면 담아 두라고 한다. 답과 겹쳐 뜨지 않게 조금 뒤에.
    func suggest(_ phrase: String, project: String?) {
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(2500))
            self?.tell(say("자주 쓰는 부탁이에요"), press: say("저장해 두기")) { [weak self] in
                self?.act(API.keep(phrase: phrase, project: project), saying: say("저장했어요. / 를 치면 나와요")) { _ in }
            }
        }
    }
}
