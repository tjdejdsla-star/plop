import Foundation
import PlopData

extension Talk {
    /// 말로 한 답이다. 일로 넘어갔다는 줄과 소식은 아니다.
    public var isAnswer: Bool {
        kind == .plop && !links.contains { if case .jobs = $0 { true } else { false } }
    }
}

extension Home {
    /// 가장 최근에 말로 한 답. 쓰는 중일 수도 있다.
    public var answer: Talk? { talk { $0.isAnswer } }

    public func talk(_ id: Int) -> Talk? { talk { $0.id == id } }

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
