import Foundation
import Observation
import PlopData
import PlopDesign
import PlopStore
import PlopText

/// 지난 대화를 화면에 늘어놓은 것.
@Observable final class RecordBook {
    struct Line: Identifiable, Equatable {
        let turn: RecordTurn
        /// 앞의 말과 벌어지는 만큼.
        let gap: CGFloat
        var id: String { RecordBook.id(turn.id) }
    }

    private(set) var lines: [Line] = []
    var isEmpty: Bool { lines.isEmpty }
    /// 맨 끝의 말. "답변 끝"은 여기에만 적는다.
    var last: Int? { lines.last?.turn.id }

    @ObservationIgnored private var written: [Int: (text: String, writing: Writing)] = [:]
    @ObservationIgnored private var growing: [Int: Live] = [:]

    static func id(_ talk: Int) -> String { "talk:\(talk)" }

    func take(_ rows: [Home.Row]) {
        let turns = RecordTurn.all(rows)
        let new = turns.indices.map { i in Line(turn: turns[i], gap: i == 0 ? 0 : Self.gap(turns[i - 1].talk, turns[i].talk)) }
        if lines != new { lines = new }
    }

    /// 같은 쪽이 잇달아 말하면 가깝게, 쪽이 바뀌면 넉넉히. 일로 간 줄의 앞뒤는 더 넉넉히.
    private static func gap(_ before: Talk, _ now: Talk) -> CGFloat {
        if before.isTrace { return now.isTrace ? 16 : RecordGap.turn }
        if now.isTrace { return before.kind == .me ? 27 : 20 }
        return before.kind == now.kind ? RecordGap.same : RecordGap.turn
    }

    // MARK: 읽어 둔 글

    func writing(_ talk: Talk) -> Writing {
        let words = talk.told.words
        if let kept = written[talk.id], kept.text == words { return kept.writing }
        let new = Writing(words)
        written[talk.id] = (words, new)
        return new
    }

    /// 여기서 쓰이는 것을 지켜본 답이면 그 글. 다 온 뒤에도 같은 것을 써서 눈앞에서 다시 그려지지 않는다.
    func live(_ talk: Talk) -> Live? {
        if talk.isDone { return growing[talk.id] }
        if let live = growing[talk.id] { return live }
        let new = Live(talk.told.words)
        growing[talk.id] = new
        return new
    }
}

enum RecordGap {
    static let same: CGFloat = pick(22, 18)
    static let turn: CGFloat = pick(34, 30)
}

extension Talk {
    /// 말풍선이 아니라 한 줄로 놓이는 것: 일로 간 말, 이어 붙인 말, 소식.
    var isTrace: Bool { kind != .me && (isHanded || (kind != .plop && place != nil)) }
}
