import Foundation
import PlopData

/// 지난 대화의 한 줄: 말 하나와, 이야기가 새로 이어지기 시작한 자리면 그 때.
public struct RecordTurn: Identifiable, Equatable, Sendable {
    public var talk: Talk
    public var time: String?

    public var id: Int { talk.id }

    /// 이만큼 쉬었다 말하면 때를 다시 적는다.
    static let rest: TimeInterval = 3600

    /// 첫 말, 날이 바뀐 말, 한참 쉰 뒤의 말, 새로 시작한 자리의 말 앞에 때를 적는다. cuts 는 새로 시작하기 바로 앞의 말.
    public static func all(_ rows: [Home.Row], cuts: Set<Int> = []) -> [RecordTurn] {
        var out: [RecordTurn] = [], day: String?, last: Talk?
        for row in rows {
            switch row {
            case .day(let name): day = name
            case .talk(let talk):
                let gap = last?.at.flatMap { talk.at?.timeIntervalSince($0) } ?? 0
                let isApart = last == nil || day != nil || gap >= rest || last.map { cuts.contains($0.id) } == true
                let time = isApart ? talk.at.map { Moment.mark($0) } ?? day : nil
                // 같은 답이 잇달아 오면 뒤의 것만 남긴다
                if let twin = out.last, repeats(twin.talk, talk) {
                    out[out.count - 1] = RecordTurn(talk: talk, time: twin.time ?? time)
                } else {
                    out.append(RecordTurn(talk: talk, time: time))
                }
                (day, last) = (nil, talk)
            case .sending: break
            }
        }
        return out
    }

    private static func repeats(_ a: Talk, _ b: Talk) -> Bool {
        a.kind != .me && b.kind != .me && a.isDone && b.isDone && !a.text.isEmpty && a.text == b.text
    }
}
