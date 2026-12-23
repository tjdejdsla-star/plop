import Foundation
import PlopData
import PlopStore

/// 위젯, 실시간 현황, 알림에서 누른 답을 본체에 전하는 손.
public nonisolated struct Answer: Sendable {
    public enum End: Sendable, Equatable {
        case done
        /// 왜 안 됐는지. 그대로 보여도 되는 말이다.
        case failed(String)
    }

    /// 확인만 하면 되는 것을 끝낼 때의 이름.
    public static let check = "check"

    /// 물음의 표("ask:12", "mine:3").
    public var ask: String
    /// 누른 단추(`Glance.Ask.Act.id`).
    public var act: String

    public init(_ ask: String, _ act: String) { (self.ask, self.act) = (ask, act) }

    /// 전하고, 쪽지에서 그 물음을 뺀다. 안 되면 까닭을 쪽지에 남긴다.
    @discardableResult
    public func give(in root: URL = .plop, by errand: () throws(Errand.Trouble) -> Errand = { () throws(Errand.Trouble) in try Errand() }) async -> End {
        guard var kept = Kept.read(in: root), let mine = kept.glance.asks.first(where: { $0.id == ask }), let call = call(on: mine) else {
            return .failed(say("이미 답한 것이에요"))
        }
        let hand: Errand
        do throws(Errand.Trouble) { hand = try errand() } catch { return slip(error == .alone ? say("컴퓨터를 이어 주세요") : say("잠금을 풀고 다시 해 주세요"), &kept, root) }
        do {
            _ = try await within(.seconds(15)) { try await hand.wire.tell(call) }
        } catch {
            return slip((error as? Fault ?? .away).line, &kept, root)
        }
        kept.glance.asks.removeAll { $0.id == ask }
        kept.slip = nil
        kept.write(in: root)
        // 답한 뒤의 모습까지 받아 오면 다음 물음과 다시 도는 일이 바로 보인다
        if let world = try? await within(.seconds(5), { try await hand.world() }) { Kept(Glance(world)).write(in: root) }
        return .done
    }

    private func call(on mine: Glance.Ask) -> Call? {
        if act == Self.check { return mine.check.map { API.check(todo: $0, done: true) } }
        return mine.acts.first { $0.id == act }?.call
    }

    private func slip(_ line: String, _ kept: inout Kept, _ root: URL) -> End {
        kept.slip = Kept.Slip(ask: ask, line: line, at: .now)
        kept.write(in: root)
        return .failed(line)
    }
}
