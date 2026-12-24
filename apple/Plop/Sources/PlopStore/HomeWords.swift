import Foundation
import PlopData

extension Talk {
    /// 말로 한 답이다. 일로 넘어갔다는 줄과 소식은 아니다. AI 가 쓰지 않았는데 스레드가 딸린 말은 알리는 말이다.
    public var isAnswer: Bool {
        kind == .plop && !isHanded && (place == nil || worker != nil)
    }
}

extension Plop {
    /// 앞의 말을 한 묶음 더 가져온다. 못 가져오면 까닭을 말하고 거짓.
    public func turnBackTalk() async -> Bool {
        guard home.hasOlder, let first = home.first, let page = await get(API.talk(before: first)) else { return false }
        home.add(older: page)
        return true
    }
}

extension Home {
    /// 가장 최근에 말로 한 답. 쓰는 중일 수도 있다.
    public var answer: Talk? { talk { $0.isAnswer } }
    /// 가장 최근에 끝까지 받은 답. 받지 못한 것은 건너뛴다.
    public var heard: Talk? { talk { $0.isAnswer && $0.isDone && !$0.hasFailed && !$0.text.isEmpty } }

    public func talk(_ id: Int) -> Talk? { talk { $0.id == id } }

    /// 이 답이 달린 내 말.
    public func asked(before id: Int) -> Talk? { talk { $0.kind == .me && $0.id < id } }

    /// 맨 끝에 있는 말의 번호.
    public var last: Int? { talk { _ in true }?.id }

    private func talk(where fits: (Talk) -> Bool) -> Talk? {
        for row in rows.reversed() {
            if case .talk(let talk) = row, fits(talk) { return talk }
        }
        return nil
    }

    /// 보냈지만 아직 본체에 적히지 않은 말.
    public var unsent: [Sending] {
        rows.compactMap { if case .sending(let line) = $0 { line } else { nil } }
    }
}

extension Home {
    /// 받아 두고 기다리는 말과, 다시 넣을 수 있는 말. 지금 답하는 중인 것과 내가 지운 것은 아니다.
    public var queued: [Held] { held.filter { $0.state != .sent && $0.state != .canceled } }
}

extension Threads {
    /// 도는 중이거나 내 차례인 스레드.
    public func chat(_ id: Int) -> Chat? { pending.first { $0.id == id } ?? running.first { $0.id == id } }
}
