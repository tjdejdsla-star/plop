import Foundation
import PlopData
import PlopStore

/// 알림의 단추로 온 답 하나. 앱을 열지 않고 본체에 전한다.
public nonisolated struct NoticeReply: Sendable {
    /// 본체에 할 말.
    public let call: Call
    /// 어느 컴퓨터의 알림인가. nil 이면 보고 있는 컴퓨터.
    public let computer: String?
    /// 이 답으로 끝나는 내 차례의 표.
    private let ask: String?

    /// 알림에 실린 것으로 할 말을 정한다. 할 말이 없는 단추(보기, 10분 뒤)면 nil.
    public init?(_ act: NoticeAct, _ info: [AnyHashable: Any], text: String? = nil) {
        func number(_ key: String) -> Int? { info[key] as? Int ?? (info[key] as? String).flatMap { Int($0) } }
        let (ask, message, job) = (number("askID"), number("msgID"), number("jobID"))
        let todo = (info["open"] as? String).flatMap { $0.hasPrefix("mine:") ? Int($0.drop { !$0.isNumber }) : nil }
        let typed = text?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let call: Call? =
            switch act {
            case .allow: ask.map { API.answer(ask: $0, .allow(.asTold)) }
            // 카드에 "이번만"이 없어도 늘 허용이 되지 않게 한 번으로 못 박는다
            case .once: ask.map { API.answer(ask: $0, .allow(.once)) }
            case .deny: ask.map { API.answer(ask: $0, .deny) }
            case .say: typed.isEmpty ? nil : message.map { API.reply(message: $0, typed) } ?? ask.map { API.answer(ask: $0, .words(typed)) }
            case .close: message.map { API.read(message: $0) }
            case .did: todo.map { API.check(todo: $0, done: true) } ?? message.map { API.read(message: $0) }
            case .retry: job.map { API.retry(job: $0) }
            case .later, .view: nil
            }
        guard let call else { return nil }
        self.call = call
        computer = info["computer"] as? String
        self.ask = act == .did ? todo.map { "mine:\($0)" } : call.path.hasPrefix("/ask/") ? ask.map { "ask:\($0)" } : nil
    }

    public enum End: Sendable, Equatable {
        case done
        /// 다른 데서 먼저 답했거나 때가 지났다.
        case late
        /// 왜 안 됐는지. 그대로 보여도 되는 말이다.
        case failed(String)
    }

    /// 물음에 답한 것인가. 아니면 다시 하기나 다 했어요다.
    public var isAnswer: Bool { call.path.hasPrefix("/ask/") || call.path.hasPrefix("/msg/") }

    /// 전한다. 안 되면 보여도 되는 까닭을 준다.
    public func give(in root: URL = .plop, by errand: (String?) throws(Errand.Trouble) -> Errand = { id throws(Errand.Trouble) in try Errand(to: id) }) async -> End {
        do throws(Errand.Trouble) {
            let hand = try errand(computer)
            do {
                _ = try await within(.seconds(20)) { try await hand.wire.tell(call) }
                if let ask, Errand.isShown(hand.computer.id, in: root) { Kept.settle(ask, in: root) }
                return .done
            } catch {
                if case .refused(let status, _) = error as? Fault, [404, 409, 410].contains(status) { return .late }
                return .failed((error as? Fault ?? .away).line)
            }
        } catch {
            return .failed(error == .alone ? say("컴퓨터를 이어 주세요") : say("잠금을 풀고 다시 해 주세요"))
        }
    }
}
