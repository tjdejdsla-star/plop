import Foundation
import PlopStore

/// 새 답을 물방울이 어떻게 전할까. 여기서 물은 말의 답은 바로 내쉬고, 다른 데서 오간 말의 답은 품고 있다가 누르면 내쉰다.
nonisolated struct HomeTelling: Equatable {
    enum Way: Equatable { case say, keep }

    /// 마지막으로 본 답의 번호. 처음 켠 기기에는 없다.
    private(set) var seen: Int?
    private var told: Int?

    init(seen: Int?) { self.seen = seen }

    /// 다 온 답 하나를 두고. 이미 전한 답이면 nil.
    mutating func hear(_ id: Int, isMine: Bool) -> Way? {
        guard let seen else {
            // 이 기기에서 처음 연 것이다. 지난 답까지 들고 와 보일 까닭이 없다
            self.seen = id
            told = id
            if isMine { return .say }
            return nil
        }
        guard id > seen, id != told else { return nil }
        told = id
        return isMine ? .say : .keep
    }

    /// 답이 화면에 나왔다.
    mutating func see(_ id: Int) { seen = max(seen ?? id, id) }
}

extension HomeTelling {
    /// 어디까지 봤는지는 기기마다 남긴다.
    static func key(_ plop: Plop) -> String { "home.seen.\(plop.id)" }
}
