import Foundation
import PlopData

/// 지난 대화의 한 묶음: 한자리에서 이어 나눈 말들.
public struct RecordPile: Identifiable, Equatable, Sendable {
    /// 첫 말의 번호. 뒤에 말이 더 와도 바뀌지 않는다.
    public let id: Int
    /// 이 묶음이 있는 날의 이름.
    public let day: String
    public fileprivate(set) var talks: [Talk]

    public var at: Date? { talks.first?.at }
    /// 내가 처음 꺼낸 말.
    public var title: String { (talks.first { $0.kind == .me } ?? talks[0]).text }
    /// 마지막에 들은 말.
    public var last: String? {
        guard talks.count > 1, let last = talks.last else { return nil }
        return last.place.flatMap { $0.result ?? $0.now } ?? last.text
    }

    /// 이만큼 쉬었다 말하면 다른 이야기로 본다.
    static let rest: TimeInterval = 3600

    /// 날이 바뀌거나, 한참 쉬었거나, 새로 시작한 자리에서 나눈다. cuts 는 새로 시작하기 바로 앞의 말.
    public static func all(_ rows: [Home.Row], cuts: Set<Int> = []) -> [RecordPile] {
        var out: [RecordPile] = [], day = "", last: Talk?
        for row in rows {
            switch row {
            case .day(let name):
                day = name
                last = nil
            case .talk(let talk):
                let gap = last.flatMap { a in a.at.flatMap { b in talk.at?.timeIntervalSince(b) } } ?? 0
                if let last, gap < rest, !cuts.contains(last.id) {
                    out[out.count - 1].talks.append(talk)
                } else {
                    out.append(RecordPile(id: talk.id, day: day, talks: [talk]))
                }
                last = talk
            case .sending: break
            }
        }
        return out
    }
}
