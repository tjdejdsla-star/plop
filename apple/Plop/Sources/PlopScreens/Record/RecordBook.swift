import Foundation
import Observation
import PlopData
import PlopDesign
import PlopStore
import PlopText

/// 지난 대화를 화면에 늘어놓은 것: 오간 말이 이어져 있고, 찾는 중이면 찾은 말만 남는다.
@Observable final class RecordBook {
    enum Line: Identifiable, Equatable {
        /// gap 은 앞의 말과 벌어지는 만큼.
        case turn(RecordTurn, gap: CGFloat)
        /// 찾은 말. 누르면 그 자리로 간다.
        case hit(Talk)

        var id: String {
            switch self {
            case .turn(let turn, _): RecordBook.id(turn.id)
            case .hit(let talk): "hit:\(talk.id)"
            }
        }
    }

    private(set) var lines: [Line] = []
    var text = "" { didSet { if text != oldValue { arrange() } } }
    var isEmpty: Bool { turns.isEmpty }
    /// 맨 끝의 말. "답변 끝"은 여기에만 적는다.
    var last: Int? { turns.last?.id }

    private var turns: [RecordTurn] = []
    @ObservationIgnored private var hays: [Int: (text: String, hay: Sift.Hay)] = [:]
    @ObservationIgnored private var written: [Int: (text: String, writing: Writing)] = [:]
    @ObservationIgnored private var growing: [Int: Live] = [:]

    static func id(_ talk: Int) -> String { "talk:\(talk)" }

    func take(_ rows: [Home.Row], cuts: Set<Int>) {
        let new = RecordTurn.all(rows, cuts: cuts)
        guard new != turns else { return }
        turns = new
        arrange()
    }

    private func arrange() {
        let new: [Line]
        if let sift = Sift(text) {
            new = turns.map(\.talk).filter { sift.finds(hay($0)) }.map(Line.hit)
        } else {
            new = turns.indices.map { i in .turn(turns[i], gap: i == 0 ? 0 : Self.gap(turns[i - 1].talk, turns[i].talk)) }
        }
        if lines != new { lines = new }
    }

    /// 같은 쪽이 잇달아 말하면 가깝게, 쪽이 바뀌면 넉넉히. 일로 간 줄의 앞뒤는 더 넉넉히.
    private static func gap(_ before: Talk, _ now: Talk) -> CGFloat {
        if before.isTrace { return now.isTrace ? 16 : RecordGap.turn }
        if now.isTrace { return before.kind == .me ? 27 : 20 }
        return before.kind == now.kind ? RecordGap.same : RecordGap.turn
    }

    private func hay(_ talk: Talk) -> Sift.Hay {
        if let kept = hays[talk.id], kept.text == talk.text { return kept.hay }
        let new = Sift.Hay(talk.text, talk.place?.title)
        hays[talk.id] = (talk.text, new)
        return new
    }

    // MARK: 읽어 둔 글

    func writing(_ talk: Talk) -> Writing {
        if let kept = written[talk.id], kept.text == talk.text { return kept.writing }
        let new = Writing(talk.text)
        written[talk.id] = (talk.text, new)
        return new
    }

    /// 여기서 쓰이는 것을 지켜본 답이면 그 글. 다 온 뒤에도 같은 것을 써서 눈앞에서 다시 그려지지 않는다.
    func live(_ talk: Talk) -> Live? {
        if talk.isDone { return growing[talk.id] }
        if let live = growing[talk.id] { return live }
        let new = Live(talk.text)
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
