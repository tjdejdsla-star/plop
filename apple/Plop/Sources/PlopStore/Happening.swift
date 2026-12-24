import Foundation
import PlopData

/// 앱을 보고 있는 동안 새로 생긴 일. 기기의 알림 대신 아래 알림 줄로 짧게 말하고, 누르면 그 자리로 간다.
public nonisolated struct Happening: Sendable, Equatable, Identifiable {
    /// 누르면 갈 곳이나 할 것.
    public enum Way: Sendable, Equatable {
        case job(Int), result(Int), record, news, usage
        /// 아이폰 잇기.
        case phone
        /// 자주 쓰는 부탁으로 저장하기.
        case keep(String, project: String?)
    }

    public let id = UUID()
    public var words: String
    /// 작을수록 급하다. 떠 있는 줄보다 덜 급한 것은 그 줄을 덮지 않는다.
    public var level: Int
    public var way: Way

    /// 앞의 소식과 견주어 새로 생긴 것 하나. 물음과 확인은 내 차례의 카드가 맡으므로 여기서 말하지 않는다.
    static func between(_ old: World, _ new: World) -> Happening? {
        var all: [Happening] = []
        let stuck = Set(old.jobs.filter(\.phase.isFailed).map(\.id))
        if let job = new.jobs.first(where: { $0.phase.isFailed && !stuck.contains($0.id) }) {
            all.append(Happening(words: clip(say("멈춘 일이 있어요 · \(job.title)")), level: 3, way: .job(job.id)))
        }
        let known = Set(old.outcomes.map(\.id)), ended = new.outcomes.filter { !known.contains($0.id) }
        if ended.count > 1 {
            all.append(Happening(words: say("끝난 일 \(ended.count)개가 있어요"), level: 4, way: .record))
        } else if let one = ended.first {
            all.append(Happening(words: clip(say("끝났어요 · \(one.title)")), level: 4, way: one.job.map(Way.result) ?? .record))
        }
        let heard = Set(old.news.map(\.id))
        if let news = new.news.last(where: { !heard.contains($0.id) && !$0.isMine && !$0.isWaiting && !$0.isQuiet && $0.level < 5 }) {
            let who = news.who ?? new.agents.first { $0.id == news.agent }?.name ?? news.agent ?? ""
            all.append(Happening(words: clip("\(who) · \(news.text.split(whereSeparator: \.isNewline).first ?? "")"), level: news.level, way: .news))
        }
        if let limit = new.limit, limit.id != old.limit?.id {
            all.append(Happening(words: limit.short ?? limit.text, level: limit.isStop ? 2 : 4, way: .usage))
        }
        return all.reduce(nil) { shown, next in shown.map { $0.level < next.level } == true ? shown : next }
    }

    /// 처음 맡긴 일이 막 끝났고 아이폰은 아직 잇지 않았다.
    static func isFirstDone(_ old: World, _ new: World) -> Bool {
        guard let first = new.firstRun, first.tasks.contains(.phone), !first.done.contains(.phone) else { return false }
        func hasDone(_ world: World) -> Bool { world.firstRun?.done.contains(.send) == true && world.outcomes.contains { $0.took != nil && $0.job != nil } }
        return !hasDone(old) && hasDone(new)
    }

    /// 알림 줄은 한 줄이다.
    private static func clip(_ words: String) -> String { words.count > 30 ? words.prefix(29) + "…" : words }
}

private nonisolated extension Job.Phase {
    var isFailed: Bool { if case .failed = self { true } else { false } }
}

extension Plop {
    /// 자주 쓰는 부탁으로 저장한다.
    public func keep(habit text: String, project: String?) { act(API.keep(habit: text, project: project), saying: say("저장했어요. / 를 치면 나와요")) { _ in } }

    /// 보낸 말의 "보냈어요"가 읽힌 다음에 묻는다.
    func offer(_ habit: String?, project: String?) {
        guard let habit else { return }
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(2.5))
            self?.happened = Happening(words: say("자주 쓰는 부탁이에요"), level: 4, way: .keep(habit, project: project))
        }
    }

    func note(from old: World, to new: World) {
        if let new = Happening.between(old, new) { happened = new }
        guard Happening.isFirstDone(old, new) else { return }
        // "끝났어요"를 덮지 않게 조금 뒤에
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(3.5))
            self?.happened = Happening(words: say("아이폰에서도 이어 볼 수 있어요"), level: 4, way: .phone)
        }
    }
}
