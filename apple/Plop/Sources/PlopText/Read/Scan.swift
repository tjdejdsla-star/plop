import Foundation

/// 글을 줄마다 읽어 덩이로 나눈다. 앞에서 뒤로 한 번만 지나가고 되돌아오지 않는다.
nonisolated struct Scan {
    /// 열린 목록 한 단계.
    struct Level {
        var indent: Int
        var ordered: Bool
        var last = 0
    }

    /// 접힌 머리 하나. 같은 크기의 다음 제목이나 </details> 를 만나면 끝난다.
    struct Fold {
        var id: Int
        /// 0 이면 <details>
        var level: Int
    }

    /// 덩이를 읽기 바로 앞의 모습. 여기부터 다시 읽으면 같은 덩이가 나온다.
    struct State {
        var offset = 0
        var count = 0
        var levels: [Level] = []
        var fold: Fold?
        var quote = 0
        /// 바로 앞이 빈 줄(또는 글의 처음)
        var gap = true
        /// [이름]: 주소
        var refs: [String: String] = [:]
        /// 아직 나오지 않은 이름을 쓴 곳이 있다
        var missing = false
    }

    /// 모으는 중인 글: 문단, 목록 항목, 강조.
    struct Open {
        enum Kind { case paragraph, item(Block.Mark), callout(Block.Callout.Kind, String?) }
        var kind = Kind.paragraph
        var bytes: [UInt8] = []
        var depth = 0
        var active = false
        /// 마지막 줄이 적힌 자리. 칸 맞춰 끊어 쓴 글인지 볼 때 쓴다.
        var lastLine = 0
    }

    struct Line {
        /// 인용 표시와 빈칸을 지난 첫 글자
        var first: Int
        var end: Int
        var next: Int
        var indent: Int
        var quote: Int
        var range: Range<Int> { first..<max(first, end) }
        var isBlank: Bool { first >= end }
    }

    let b: Bytes
    /// 뒤에 글이 더 올 수 있다. 끝에서 쓰다 만 표시는 보이지 않게 둔다.
    let growing: Bool
    var blocks: [Block]
    var state: State
    /// 마지막 덩이를 읽기 바로 앞. 글이 더 오면 여기부터 다시 읽는다.
    private(set) var mark: State
    var open = Open()
    /// 이 자리까지는 수식을 닫는 표시가 없는 것을 안다
    var noFormula = 0
    /// 쓰다 만 끝 줄이 앞 덩이(표)에 들어갈 수도 있다. 다음에는 그 덩이부터 다시 읽는다.
    var held = false

    /// 문단 하나가 이보다 길면 나눈다. 한 덩이가 너무 크면 화면이 그것을 앉히느라 멈춘다.
    static let longest = 6_000

    init(_ b: Bytes, growing: Bool, blocks: [Block], from state: State) {
        self.b = b
        self.growing = growing
        self.blocks = blocks
        self.state = state
        mark = state
    }

    mutating func read() {
        while state.offset < b.count {
            if !open.active {
                state.count = blocks.count
                if !held { mark = state }
            }
            step()
        }
        flush(tail: true)
    }

    func line(at offset: Int) -> Line {
        let stop = b.lineEnd(offset)
        var end = stop, i = offset, indent = 0, quote = 0
        while end > offset, b[end - 1].isBlank { end -= 1 }
        while i < end {
            switch b[i] {
            case Sign.space: indent += 1
            case Sign.tab: indent += 4 - indent % 4
            case Sign.greater where indent < 4:
                quote += 1
                indent = 0
                if i + 1 < end, b[i + 1] == Sign.space { i += 1 }
            default: return Line(first: i, end: end, next: min(stop + 1, b.count), indent: indent, quote: quote)
            }
            i += 1
        }
        return Line(first: end, end: end, next: min(stop + 1, b.count), indent: indent, quote: quote)
    }

    private mutating func step() {
        let l = line(at: state.offset)
        if growing, l.next == b.count, b.last != Sign.newline, undecided(l) {
            state.offset = b.count
            return
        }
        if l.quote != state.quote {
            flush()
            state.quote = l.quote
            state.levels = []
        }
        if l.isBlank {
            flush()
            state.gap = true
            state.offset = l.next
            return
        }
        if !special(l) { words(l) }
        state.gap = false
    }

    /// 첫 글자로 갈래를 고른다. 읽었으면 다음 줄로 넘어가 있다.
    private mutating func special(_ l: Line) -> Bool {
        switch b[l.first] {
        case Sign.tick, Sign.wave: return fence(l)
        case Sign.hash: return heading(l)
        case Sign.dash, Sign.star, Sign.under, Sign.plus: return rule(l) || item(l) || indented(l)
        case Sign.equal: return underlined(l)
        case Sign.bar: return table(l)
        case Sign.less: return html(l)
        case Sign.dollar, Sign.back: return formula(l)
        case Sign.openSquare: return callout(l) || definition(l) || looseTable(l)
        case 0x30...0x39, 0xC2, 0xE2: return item(l) || looseTable(l) || indented(l)
        default: return looseTable(l) || indented(l)
        }
    }

    /// 표시만 있고 뒷글이 아직 오지 않은 끝 줄("-", "##", "``", "1."). 무엇이 될지 몰라 기다린다.
    private func undecided(_ l: Line) -> Bool {
        let r = l.range
        guard !r.isEmpty else { return l.quote > 0 }
        switch b[r.lowerBound] {
        case Sign.hash, Sign.dash, Sign.star, Sign.under, Sign.tick, Sign.wave, Sign.plus, Sign.equal, Sign.bar, Sign.dollar, Sign.less:
            return r.count <= 200 && b.only(r) { $0 == b[r.lowerBound] }
        case Sign.openSquare, Sign.bang, Sign.back: return r.count <= 6 && b.only(r) { $0.isPunctuation }
        case 0x30...0x39: return r.count <= 6 && b.only(r) { $0.isDigit || $0 == Sign.dot || $0 == Sign.closeRound }
        default: return false
        }
    }

    // MARK: 문단

    /// 보통 글 한 줄. 모으던 글이 있으면 잇는다.
    mutating func words(_ l: Line) {
        if !open.active { begin(.paragraph, depth: settle(l.indent)) }
        take(l.range)
        state.offset = l.next
    }

    mutating func begin(_ kind: Open.Kind, depth: Int) {
        open.kind = kind
        open.depth = depth
        open.active = true
        open.lastLine = 0
        open.bytes.removeAll(keepingCapacity: true)
    }

    mutating func take(_ r: Range<Int>) {
        if !open.bytes.isEmpty {
            open.bytes.append(wrapped(before: r) ? Sign.space : Sign.newline)
            open.lastLine = open.bytes.count
        }
        open.bytes.append(contentsOf: UnsafeBufferPointer(rebasing: b[r]))
    }

    /// 칸 수를 맞추려고 끊은 영어 줄인가. 그 밖의 줄바꿈은 쓴 사람의 뜻이라 살린다.
    private func wrapped(before r: Range<Int>) -> Bool {
        guard let last = open.bytes.last, open.bytes.count - open.lastLine >= 60, !r.isEmpty else { return false }
        let first = b[r.lowerBound]
        return (last.isWord || last == UInt8(ascii: ",")) && (first == Sign.openRound || first.isDigit || (first >= 0x61 && first <= 0x7A))
    }

    /// 모으던 글을 덩이로 낸다.
    mutating func flush(tail: Bool = false) {
        guard open.active else { return }
        open.active = false
        let got = inline(open.bytes, tail: tail)
        switch open.kind {
        case .paragraph:
            if let small = smallHeading(got.text) {
                add(.heading(.init(level: 4, text: small)))
            } else if !got.text.isEmpty {
                addLong(got.text) { .paragraph($0) }
            }
        case .item(let mark):
            if !got.text.isEmpty || (tail && growing) { addLong(got.text) { .item(mark, $0) } }
        case .callout(let kind, let label):
            if !got.text.isEmpty {
                add(.callout(.init(kind: kind, label: label, text: got.text)))
                // 강조는 인용 표시로 적지만 인용이 아니다
                blocks[blocks.count - 1].quote = max(0, state.quote - 1)
            }
        }
        for p in got.pictures { add(.picture(p), depth: open.depth) }
    }

    /// 굵은 글 한 줄뿐인 문단은 작은 제목으로 쓴 것이다.
    private func smallHeading(_ t: Inline) -> Inline? {
        guard open.depth == 0, state.quote == 0, open.bytes.count <= 120, !t.isEmpty else { return nil }
        guard t.pieces.allSatisfy({ $0.style.contains(.bold) && $0.link == nil && !$0.text.contains("\n") }) else { return nil }
        guard let end = t.pieces.last?.text.last, !".。!?".contains(end) else { return nil }
        return Inline(t.pieces.map { Piece($0.text, $0.style.subtracting(.bold)) })
    }

    private mutating func addLong(_ text: Inline, _ make: (Inline) -> Block.Body) {
        guard open.bytes.count > Self.longest else { return add(make(text), depth: open.depth) }
        for (i, part) in text.split(every: Self.longest).enumerated() {
            add(i == 0 ? make(part) : .paragraph(part), depth: open.depth, follows: i > 0)
        }
    }

    mutating func add(_ body: Block.Body, depth: Int = 0, follows: Bool = false) {
        blocks.append(Block(id: blocks.count, body, depth: depth, quote: min(state.quote, 4), under: state.fold?.id, follows: follows))
    }

    mutating func inline(_ bytes: [UInt8], tail: Bool = false) -> InlineReader.Result {
        let got = bytes.withUnsafeBufferPointer { InlineReader.read($0, growing: tail && growing, refs: state.refs) }
        if got.missing { state.missing = true }
        return got
    }

    mutating func inline(_ r: Range<Int>, tail: Bool = false) -> InlineReader.Result {
        let got = InlineReader.read(UnsafeBufferPointer(rebasing: b[r]), growing: tail && growing, refs: state.refs)
        if got.missing { state.missing = true }
        return got
    }
}

nonisolated extension Inline {
    /// 긴 글을 읽기 좋은 자리(문장 끝, 빈칸)에서 나눈다.
    func split(every limit: Int) -> [Inline] {
        var out: [Inline] = [], now: [Piece] = [], used = 0
        for piece in pieces {
            var rest = piece.text[...]
            while used + rest.utf8.count > limit {
                var edge = rest.utf8.index(rest.startIndex, offsetBy: max(0, limit - used))
                while edge > rest.startIndex, rest.utf8[edge] & 0xC0 == 0x80 { edge = rest.utf8.index(before: edge) }
                let head = rest[..<edge].unicodeScalars
                let cut = head.lastIndex { ".!?。\n".unicodeScalars.contains($0) } ?? head.lastIndex(of: " ")
                let at = cut.map { head.index(after: $0) } ?? edge
                if at > rest.startIndex { now.append(Piece(String(rest[..<at]), piece.style, link: piece.link)) }
                if !now.isEmpty { out.append(Inline(now)) }
                now = []
                used = 0
                rest = rest[at...]
            }
            if !rest.isEmpty {
                now.append(Piece(String(rest), piece.style, link: piece.link))
                used += rest.utf8.count
            }
        }
        if !now.isEmpty { out.append(Inline(now)) }
        return out
    }
}
