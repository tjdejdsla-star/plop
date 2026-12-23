import Foundation
import struct PlopData.Output

nonisolated extension Term {
    /// 보고 싶은 줄: 늘 맨 끝, 또는 되감아 보는 자리.
    enum Want: Sendable {
        case tail(Int)
        case lines(Range<Int>)
    }

    /// 새로 그린 한 장. 이미 가진 줄은 다시 보내지 않는다.
    struct Picture: Sendable {
        struct Row: Sendable { let line: Int, stamp: Int, tile: Tile }
        var frame: Frame
        var rows: [Row]
        var cursor: Tile?
        /// 화면에 있어야 할 줄마다의 도장. 여기 없는 줄은 치운다.
        var stamps: [Int: Int]
    }

    /// 터미널 하나의 화면 계산과 그리기. 모두 화면 밖에서 한다.
    actor Console {
        private var machine = Machine(columns: 80, rows: 24)
        private var reader = Reader()
        private var painter: Painter?

        /// 셸이 보낸 글을 읽는다. 답은 셸이 물은 것에 돌려줄 글.
        /// 적힌 때의 크기로 읽고 나서 이 화면의 크기로 접는다. 셸은 줄을 고쳐 쓸 때 제 화면의 폭을 믿는다.
        func hear(_ words: String, afresh: Bool, sized: Output.Size? = nil, then own: Output.Size? = nil) -> String {
            if afresh {
                let ground = machine.ground
                machine = Machine(columns: machine.columns, rows: machine.rows)
                machine.ground = ground
                reader = Reader()
            }
            if let sized { machine.resize(sized.columns, sized.rows) }
            reader.read(words, into: &machine)
            if let own { machine.resize(own.columns, own.rows) }
            return machine.takeAnswers()
        }

        func resize(_ columns: Int, _ rows: Int) { machine.resize(columns, rows) }

        var holds: Bool { machine.modes.holds }

        func draw(_ want: Want, have: [Int: Int], _ face: Face, back: [Tile]) -> Picture {
            let painter = brush(face)
            painter.take(back: back)
            let lines: Range<Int> =
                switch want {
                case .tail(let count): max(machine.oldest, machine.end - count)..<machine.end
                case .lines(let lines): lines
                }
            var frame = machine.frame(lines)
            var picture = Picture(frame: frame, rows: [], cursor: nil, stamps: [:])
            for (i, strip) in frame.strips.enumerated() {
                let line = frame.first + i
                picture.stamps[line] = strip.stamp
                if have[line] == strip.stamp { continue }
                if let tile = painter.paint(strip.cells[...], columns: frame.columns, joined: frame.joined) {
                    picture.rows.append(.init(line: line, stamp: strip.stamp, tile: tile))
                }
            }
            if frame.modes.shows, frame.caret == .block, let strip = frame[frame.cursor.line] { picture.cursor = painter.cursor(strip.cells[frame.cursor.x], joined: frame.joined) }
            frame.strips = []
            picture.frame = frame
            return picture
        }

        private func brush(_ face: Face) -> Painter {
            if let painter, painter.face == face { return painter }
            let new = Painter(face)
            painter = new
            let palette = Palette.of(face)
            machine.ground = (palette.ink, palette.paper)
            return new
        }

        /// 아직 짜 맞추는 중인 글자를 밑줄과 함께 그린다.
        func paint(_ word: String, _ face: Face) -> Tile? {
            var (machine, reader) = (Machine(columns: 60, rows: 2), Reader())
            reader.read("\u{1B}[4m" + word.replacingOccurrences(of: "\u{1B}", with: ""), into: &machine)
            let columns = max(1, machine.plane.x)
            return brush(face).paint(machine.plane.strips[0].cells[..<columns], columns: columns, joined: machine.joined)
        }

        // MARK: 읽기

        func text(_ span: Span) -> String { machine.text(span) }
        func everything() -> Span { machine.everything }
        func word(at spot: Spot) -> Span { machine.word(at: spot) }
        func paragraph(at line: Int) -> Span { machine.paragraph(at: line) }
        func link(at spot: Spot) -> Link? { machine.link(at: spot) }
        func find(_ word: String) -> [Span] { machine.find(word) }
        /// 화면 읽기에 들려줄 글: 지금 보이는 줄들.
        func spoken() -> String { machine.text(Span(from: Spot(line: machine.base, x: 0), to: Spot(line: machine.end - 1, x: machine.columns))) }
    }
}
