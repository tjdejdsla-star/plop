import Foundation

nonisolated extension Term {
    /// 그릴 한 장. 보이는 줄과 커서, 켜진 것들.
    struct Frame: Sendable {
        var strips: [Strip] = []
        /// strips 첫 줄의 번호.
        var first = 0
        /// 되감을 수 있는 가장 오래된 줄과, 화면 첫 줄, 화면 마지막 줄의 다음.
        var oldest = 0
        var base = 0
        var end = 0
        var columns = 0
        var rows = 0
        var cursor = Spot(line: 0, x: 0)
        var caret = Caret.block
        var modes = Modes()
        var joined: [String] = [""]

        var count: Int { end - oldest }
        subscript(line: Int) -> Strip? { strips.indices.contains(line - first) ? strips[line - first] : nil }
    }

    /// 누르면 열리는 주소와 그 자리.
    struct Link: Equatable, Sendable {
        let url: URL
        let span: Span
    }
}

/// 화면의 글을 읽는 길: 복사, 낱말 고르기, 찾기, 링크.
nonisolated extension Term.Machine {
    typealias Spot = Term.Spot
    typealias Span = Term.Span

    var end: Int { base + rows }

    /// 다른 화면에서는 되감을 것이 없다.
    var oldest: Int { modes.isOther ? base : dropped }

    func strip(_ line: Int) -> Term.Strip? {
        if line >= base { return line < end ? plane.strips[line - base] : nil }
        return line >= dropped ? past[line - dropped] : nil
    }

    func frame(_ lines: Range<Int>) -> Term.Frame {
        let lines = lines.clamped(to: oldest..<end)
        var frame = Term.Frame()
        frame.strips = lines.compactMap(strip)
        (frame.first, frame.oldest, frame.base, frame.end) = (lines.lowerBound, oldest, base, end)
        (frame.columns, frame.rows) = (columns, rows)
        frame.cursor = Spot(line: base + plane.y, x: plane.x)
        (frame.caret, frame.modes, frame.joined) = (caret, modes, joined)
        return frame
    }

    // MARK: 복사

    func text(_ span: Span) -> String {
        guard !span.isEmpty else { return "" }
        var text = ""
        for line in max(span.from.line, oldest)...max(oldest, min(span.to.line, end - 1)) {
            guard let strip = strip(line) else { continue }
            let range = (line == span.from.line ? span.from.x : 0)..<(line == span.to.line ? span.to.x : Int.max)
            let isWhole = range.upperBound >= strip.cells.count
            let last = min(range.upperBound, isWhole && !strip.wraps ? strip.used : strip.cells.count)
            if range.lowerBound < last {
                for cell in strip.cells[range.lowerBound..<last] where cell.style.isDisjoint(with: .silent) { text += word(cell) }
            }
            if line < span.to.line, !strip.wraps { text += "\n" }
        }
        return text
    }

    /// 가진 글의 처음부터 끝까지. 화면 아래의 빈 줄은 글이 아니다.
    var everything: Span {
        let last = (oldest..<end).last { strip($0)?.cells.contains { !$0.isBlank } == true } ?? oldest
        return Span(from: Spot(line: oldest, x: 0), to: Spot(line: last, x: columns))
    }

    /// 두 번 눌러 고르는 낱말. 파일 길과 주소는 한 낱말로 본다.
    func word(at spot: Spot) -> Span {
        guard let strip = strip(spot.line), spot.x < strip.cells.count else { return Span(from: spot, to: spot) }
        let isWord = Self.isWord(strip.cells[spot.x], word)
        var (left, right) = (spot.x, spot.x)
        while left > 0, Self.isWord(strip.cells[left - 1], word) == isWord { left -= 1 }
        while right < strip.cells.count - 1, Self.isWord(strip.cells[right + 1], word) == isWord { right += 1 }
        return Span(from: Spot(line: spot.line, x: left), to: Spot(line: spot.line, x: right + 1))
    }

    private static func isWord(_ cell: Term.Cell, _ word: (Term.Cell) -> String) -> Bool {
        if cell.style.contains(.tail) { return true }
        guard let first = word(cell).unicodeScalars.first else { return false }
        return first.properties.isAlphabetic || first.properties.numericType != nil || first.value > 0x2FFF || "/-_.~:@%+=?&#".unicodeScalars.contains(first)
    }

    /// 세 번 눌러 고르는 줄. 넘쳐서 이어진 줄까지.
    func paragraph(at line: Int) -> Span {
        let (first, last) = whole(line)
        return Span(from: Spot(line: first, x: 0), to: Spot(line: last, x: columns))
    }

    /// 이어진 줄의 처음과 끝.
    private func whole(_ line: Int) -> (Int, Int) {
        var (first, last) = (line, line)
        while first > oldest, strip(first - 1)?.wraps == true { first -= 1 }
        while last < end - 1, strip(last)?.wraps == true { last += 1 }
        return (first, last)
    }

    // MARK: 이어 읽기

    /// 넘쳐서 이어진 줄을 한 글로 붙인 것. 글의 어디가 화면의 어디인지 함께 안다.
    private struct Passage {
        var text = ""
        /// 글자(UTF-16) 하나마다의 자리.
        var spots: [Spot] = []
        var end = Spot(line: 0, x: 0)

        func span(_ range: NSRange) -> Span? {
            guard range.length > 0, range.location + range.length <= spots.count else { return nil }
            let last = spots[range.location + range.length - 1]
            let next = spots[(range.location + range.length)...].first { $0 != last } ?? end
            return Span(from: spots[range.location], to: next.line == last.line ? next : Spot(line: last.line, x: last.x + 1))
        }
    }

    private func passage(_ first: Int, _ last: Int) -> Passage {
        var passage = Passage()
        for line in first...last {
            guard let strip = strip(line) else { continue }
            for (x, cell) in strip.cells[..<(strip.wraps ? strip.cells.count : strip.used)].enumerated() where cell.style.isDisjoint(with: .silent) {
                let word = word(cell)
                passage.text += word
                for _ in 0..<word.utf16.count { passage.spots.append(Spot(line: line, x: x)) }
            }
            passage.end = Spot(line: line, x: strip.used)
        }
        return passage
    }

    // MARK: 찾기

    /// 가진 글 전체에서 찾는다. 크고 작은 글자를 가리지 않는다.
    func find(_ word: String, most: Int = 2000) -> [Span] {
        guard !word.isEmpty else { return [] }
        var (found, line) = ([Span](), oldest)
        while line < end, found.count < most {
            let last = whole(line).1
            let passage = passage(line, last)
            let text = passage.text as NSString
            var from = 0
            while from < text.length {
                let at = text.range(of: word, options: .caseInsensitive, range: NSRange(location: from, length: text.length - from))
                guard at.location != NSNotFound, at.length > 0 else { break }
                if let span = passage.span(at) { found.append(span) }
                from = at.location + at.length
            }
            line = last + 1
        }
        return found
    }

    // MARK: 링크

    private static let web = try? NSRegularExpression(pattern: #"https?://[^\s<>"'`|│]+"#)
    /// 문장 끝의 점이나 괄호는 주소가 아니다.
    private static let closing = CharacterSet(charactersIn: ".,;:!?)]}'\"")

    func link(at spot: Spot) -> Term.Link? {
        guard let strip = strip(spot.line), spot.x >= 0, spot.x < strip.cells.count else { return nil }
        let given = strip.cells[spot.x].link
        if given != 0, let url = Self.open(links[Int(given)]) {
            var (left, right) = (spot.x, spot.x)
            while left > 0, strip.cells[left - 1].link == given { left -= 1 }
            while right < strip.cells.count - 1, strip.cells[right + 1].link == given { right += 1 }
            return Term.Link(url: url, span: Span(from: Spot(line: spot.line, x: left), to: Spot(line: spot.line, x: right + 1)))
        }
        let (first, last) = whole(spot.line)
        let passage = passage(first, last)
        for match in Self.web?.matches(in: passage.text, range: NSRange(location: 0, length: passage.spots.count)) ?? [] {
            var text = (passage.text as NSString).substring(with: match.range)
            while let end = text.unicodeScalars.last, Self.closing.contains(end), !(end == ")" && text.filter { $0 == ")" }.count <= text.filter { $0 == "(" }.count) { text.unicodeScalars.removeLast() }
            guard let span = passage.span(NSRange(location: match.range.location, length: text.utf16.count)) else { continue }
            if span.from <= spot, spot < span.to { return Self.open(text).map { Term.Link(url: $0, span: span) } }
        }
        return nil
    }

    /// 웹 주소만 연다. 셸이 보낸 글이 다른 앱을 켜지 못하게.
    private static func open(_ text: String) -> URL? {
        guard let url = URL(string: text), ["http", "https"].contains(url.scheme?.lowercased()) else { return nil }
        return url
    }
}
