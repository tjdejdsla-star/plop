import Foundation
import Observation
import PlopData
import PlopStore
import PlopText

/// 지난 대화를 화면에 늘어놓은 것: 어느 묶음을 펼쳤고, 무엇을 찾고 있나.
@Observable final class RecordBook {
    enum Line: Identifiable, Equatable {
        case day(String)
        case closed(RecordPile)
        /// 펼친 묶음의 머리. 맨 끝 묶음은 접지 않는다.
        case open(RecordPile, isLast: Bool)
        case talk(Talk)
        /// 찾은 말. 누르면 그 묶음이 펼쳐진다.
        case hit(Talk, pile: Int)

        var id: String {
            switch self {
            case .day(let name): "day:\(name)"
            case .closed(let pile), .open(let pile, _): "pile:\(pile.id)"
            case .talk(let talk): RecordBook.id(talk.id)
            case .hit(let talk, _): "hit:\(talk.id)"
            }
        }
    }

    private(set) var lines: [Line] = []
    var text = "" { didSet { if text != oldValue { arrange() } } }
    var isEmpty: Bool { piles.isEmpty }

    private var piles: [RecordPile] = []
    @ObservationIgnored private var opened: Set<Int> = []
    @ObservationIgnored private var hays: [Int: (text: String, hay: Sift.Hay)] = [:]
    @ObservationIgnored private var written: [Int: (text: String, writing: Writing)] = [:]
    @ObservationIgnored private var growing: [Int: Live] = [:]

    static func id(_ talk: Int) -> String { "talk:\(talk)" }

    func take(_ rows: [Home.Row], cuts: Set<Int>) {
        let new = RecordPile.all(rows, cuts: cuts)
        guard new != piles else { return }
        piles = new
        arrange()
    }

    func toggle(_ pile: Int) {
        if opened.remove(pile) == nil { opened.insert(pile) }
        arrange()
    }

    /// 찾던 것을 거두고 그 말이 있는 묶음을 편다.
    func open(_ pile: Int) {
        opened.insert(pile)
        text = ""
    }

    private func arrange() {
        let sift = Sift(text)
        var out: [Line] = [], day: String?
        for pile in piles {
            let found = sift.map { sift in pile.talks.filter { sift.finds(hay($0)) }.map { Line.hit($0, pile: pile.id) } }
            if found?.isEmpty == true { continue }
            if pile.day != day { out.append(.day(pile.day)) }
            day = pile.day
            if let found { out += found } else { out += spread(pile) }
        }
        if lines != out { lines = out }
    }

    private func spread(_ pile: RecordPile) -> [Line] {
        let isLast = pile.id == piles.last?.id
        guard isLast || opened.contains(pile.id) else { return [.closed(pile)] }
        return [.open(pile, isLast: isLast)] + Self.merge(pile.talks).map(Line.talk)
    }

    /// 한 묶음에서 같은 스레드의 소식은 처음 자리에 한 줄로 모으고, 내용은 가장 나중 것으로 바꾼다.
    private static func merge(_ talks: [Talk]) -> [Talk] {
        var out: [Talk] = [], seats: [Int: Int] = [:]
        for talk in talks {
            guard talk.kind != .me, !talk.isAnswer, let thread = talk.place?.id else {
                out.append(talk)
                continue
            }
            if let seat = seats[thread] {
                out[seat].place = talk.place
            } else {
                seats[thread] = out.count
                out.append(talk)
            }
        }
        return out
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
