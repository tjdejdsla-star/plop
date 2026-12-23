/// 터미널에 찍히는 글을 줄로 바꾼다. 색은 네 단계의 짙기로 줄이고, 같은 줄을 덮어쓰는 진행 표시는 마지막 것만 남긴다.
nonisolated struct Ansi: Sendable {
    enum Shade: UInt8, Sendable { case normal, strong, soft, faint }

    struct Style: Sendable, Equatable {
        var shade = Shade.normal
        var bold = false
        var dim = false
        var inverse = false
    }

    struct Span: Sendable, Equatable {
        var text: String
        var style: Style
    }

    /// 쉰 줄 묶음. 줄마다 뷰를 만들지 않고, 여러 줄에 걸쳐 고를 수 있다.
    struct Chunk: Sendable, Equatable, Identifiable {
        let id: Int
        var lines: [[Span]] = [[]]
        /// 바뀐 횟수. 줄을 하나하나 견주지 않아도 달라졌는지 안다.
        var turn = 0
        static func == (a: Chunk, b: Chunk) -> Bool { a.id == b.id && a.turn == b.turn }
    }

    private(set) var chunks: [Chunk] = [Chunk(id: 0)]
    private(set) var count = 1
    private var style = Style()
    /// 지금 쓰는 줄. 진행 표시가 위로 올라가면 끝에서 몇 줄 위가 된다.
    private var up = 0
    /// 줄 앞으로 돌아갔다. 다음 글자가 오면 그 줄을 지우고 새로 쓴다.
    private var back = false
    /// 조각의 끝에서 잘린 표시
    private var rest: [Unicode.Scalar] = []
    /// 이보다 많아지면 오래된 줄부터 버린다.
    var most: Int

    static let step = 50, longest = 4_000

    init(most: Int = 20_000) { self.most = max(most, Self.step * 2) }

    mutating func add(_ piece: String) {
        let text = rest + Array(piece.unicodeScalars)
        rest = []
        var i = 0, run = String.UnicodeScalarView()
        func end(_ me: inout Ansi) {
            if !run.isEmpty { me.write(String(run)) }
            run = .init()
        }
        while i < text.count {
            let c = text[i]
            switch c.value {
            case 0x1B:
                guard let next = Self.escape(text, i) else {
                    end(&self)
                    // 끝이 아직 오지 않은 표시는 다음 조각과 이어 읽는다
                    if text.count - i < 200 { rest = Array(text[i...]) }
                    return
                }
                end(&self)
                apply(text[i..<next])
                i = next
                continue
            case 0x0A:
                end(&self)
                newline()
            case 0x0D:
                end(&self)
                back = true
            case 0x08:
                if !run.isEmpty { run.removeLast() }
            case 0x09: run.append(contentsOf: "    ".unicodeScalars)
            case 0..<0x20, 0x7F: break
            default: run.append(c)
            }
            i += 1
        }
        end(&self)
    }

    // MARK: 줄

    private mutating func write(_ text: String) {
        at { line, style, back in
            if back { line = [] }
            back = false
            guard line.reduce(0, { $0 + $1.text.utf8.count }) < Self.longest else { return }
            if line.last?.style == style { line[line.count - 1].text += text } else { line.append(Span(text: text, style: style)) }
        }
    }

    private mutating func newline() {
        back = false
        if up > 0 { up -= 1; return }
        count += 1
        if chunks[chunks.count - 1].lines.count >= Self.step {
            chunks.append(Chunk(id: chunks[chunks.count - 1].id + 1))
        } else {
            chunks[chunks.count - 1].lines.append([])
            chunks[chunks.count - 1].turn += 1
        }
        while count > most, let first = chunks.first {
            count -= first.lines.count
            chunks.removeFirst()
        }
    }

    private mutating func at(_ change: (inout [Span], Style, inout Bool) -> Void) {
        var c = chunks.count - 1, left = up
        while left >= chunks[c].lines.count, c > 0 { left -= chunks[c].lines.count; c -= 1 }
        let l = max(0, chunks[c].lines.count - 1 - left)
        change(&chunks[c].lines[l], style, &back)
        chunks[c].turn += 1
    }

    // MARK: 표시

    /// 표시 하나의 끝. 아직 다 오지 않았으면 nil.
    private static func escape(_ t: [Unicode.Scalar], _ i: Int) -> Int? {
        guard i + 1 < t.count else { return nil }
        switch t[i + 1] {
        case "[": return t[(i + 2)...].firstIndex { (0x40...0x7E).contains($0.value) }.map { $0 + 1 }
        case "]", "P", "_", "^":
            for k in (i + 2)..<t.count where t[k].value == 0x07 || t[k].value == 0x1B { return t[k].value == 0x07 ? k + 1 : k + 1 < t.count ? k + 2 : nil }
            return nil
        case "(", ")", "#", "%": return i + 2 < t.count ? i + 3 : nil
        default: return i + 2
        }
    }

    private mutating func apply(_ s: ArraySlice<Unicode.Scalar>) {
        guard s.count >= 3, s[s.startIndex + 1] == "[", let kind = s.last else { return }
        let numbers = String(String.UnicodeScalarView(s.dropFirst(2).dropLast())).split(omittingEmptySubsequences: false) { $0 == ";" || $0 == ":" }.map { Int($0) ?? 0 }
        switch kind {
        case "m": paint(numbers.isEmpty ? [0] : numbers)
        case "K" where numbers.first == 2: at { line, _, _ in line = [] }
        case "A":
            up = min(up + max(1, numbers.first ?? 1), min(count - 1, 200))
            back = true
        case "B": up = max(0, up - max(1, numbers.first ?? 1))
        case "G" where (numbers.first ?? 1) <= 1: back = true
        case "J" where numbers.first == 2 || numbers.first == 3: break
        default: break
        }
    }

    private mutating func paint(_ n: [Int]) {
        var i = 0
        while i < n.count {
            switch n[i] {
            case 0: style = Style()
            case 1: style.bold = true
            case 2: style.dim = true
            case 7: style.inverse = true
            case 22: (style.bold, style.dim) = (false, false)
            case 27: style.inverse = false
            case 30...37: style.shade = Self.shade(n[i] - 30)
            case 90...97: style.shade = Self.shade(n[i] - 82)
            case 39: style.shade = .normal
            case 38:
                if i + 2 < n.count, n[i + 1] == 5 { style.shade = Self.wide(n[i + 2]); i += 2 } else if i + 4 < n.count, n[i + 1] == 2 { style.shade = Self.tone(n[i + 2], n[i + 3], n[i + 4]); i += 4 }
            case 48:
                if i + 2 < n.count, n[i + 1] == 5 { i += 2 } else if i + 4 < n.count, n[i + 1] == 2 { i += 4 }
            default: break
            }
            i += 1
        }
    }

    /// 빨강과 노랑은 눈여겨보라는 뜻이라 또렷하게, 파랑 쪽은 덧붙이는 말이라 옅게.
    private static func shade(_ c: Int) -> Shade {
        switch c {
        case 1, 3, 9, 11: .strong
        case 4, 5, 6, 12, 13, 14: .soft
        case 0, 8: .faint
        default: .normal
        }
    }

    private static func wide(_ c: Int) -> Shade {
        if c < 16 { return shade(c) }
        if c >= 232 { return c >= 250 ? .normal : .faint }
        let v = c - 16
        return tone(v / 36 * 51, v / 6 % 6 * 51, v % 6 * 51)
    }

    private static func tone(_ r: Int, _ g: Int, _ b: Int) -> Shade {
        let high = max(r, g, b), low = min(r, g, b)
        if high - low < 40 { return high > 190 ? .normal : .faint }
        return r == high && b < 160 ? .strong : g == high ? .normal : .soft
    }

    /// 표시를 모두 뺀 글.
    var plain: String { chunks.flatMap(\.lines).map { $0.map(\.text).joined() }.joined(separator: "\n") }
}
