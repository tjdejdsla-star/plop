/// 목록. 들여쓰기 칸 수를 제각각으로 쓰는 글이 많아 두 칸만 들어가도 안쪽으로 본다.
nonisolated extension Scan {
    private struct Marker {
        var number: Int?
        var after: Int
    }

    mutating func item(_ l: Line) -> Bool {
        guard var m = marker(at: l.first, to: l.end) else { return false }
        flush()
        var indent = l.indent
        var depth = enter(indent, &m)
        // "- - 글"처럼 표시가 겹치면 안쪽 것만 남긴다
        while let inner = marker(at: m.after, to: l.end), depth < 12 {
            indent += 2
            m = inner
            depth = enter(indent, &m)
        }
        var r = b.trimmed(m.after..<max(m.after, l.end))
        var mark = m.number.map(Block.Mark.number) ?? .dot
        if let done = check(r) {
            mark = .check(done)
            r = b.trimmed(r.lowerBound + 3..<r.upperBound)
        }
        // "1. ```js" 처럼 항목 안에서 바로 코드가 열린다
        if b.run(at: r.lowerBound, to: r.upperBound) >= 3, let c = r.first.map({ b[$0] }), c == Sign.tick || c == Sign.wave {
            return fence(Line(first: r.lowerBound, end: l.end, next: l.next, indent: indent + 2, quote: l.quote))
        }
        begin(.item(mark), depth: depth)
        open.bytes.append(contentsOf: UnsafeBufferPointer(rebasing: b[r]))
        state.offset = l.next
        return true
    }

    /// 들여 쓰지 않은 글이 오면 목록은 끝난다. 남은 단계의 수가 그 덩이의 깊이다.
    mutating func settle(_ indent: Int) -> Int {
        while let last = state.levels.last, indent < last.indent + 2 { state.levels.removeLast() }
        return state.levels.count
    }

    /// 이 표시가 놓일 단계를 찾고 번호를 정한다.
    private mutating func enter(_ indent: Int, _ m: inout Marker) -> Int {
        let ordered = m.number != nil
        var closed = false
        while state.levels.count > 1, let last = state.levels.last, indent < last.indent - 1 {
            closed = !last.ordered
            state.levels.removeLast()
        }
        if let last = state.levels.last, indent < last.indent + 2 {
            if closed, last.ordered, !ordered {
                // 안쪽 점 목록이 끝나고 바깥에 다시 나온 점은 새 목록이다
                state.levels[state.levels.count - 1] = Level(indent: indent, ordered: false)
            } else if last.ordered != ordered, !swap(to: ordered, at: indent) {
                nest(indent, ordered)
            }
        } else {
            nest(indent, ordered)
        }
        if let n = m.number {
            // 모두 "1." 로 적은 목록도 차례대로 센다
            let last = state.levels[state.levels.count - 1].last
            m.number = n > last ? n : last + 1
            state.levels[state.levels.count - 1].last = m.number ?? n
        }
        return state.levels.count
    }

    private mutating func nest(_ indent: Int, _ ordered: Bool) {
        if state.levels.count < 12 { state.levels.append(Level(indent: indent, ordered: ordered)) }
    }

    /// 같은 들여쓰기에서 번호와 점이 바뀌었다. 번호 바로 아래의 점은 그 번호에 딸린 것이고, 다시 번호가 나오면 원래 단계로 돌아간다.
    private mutating func swap(to ordered: Bool, at indent: Int) -> Bool {
        guard ordered else { return false }
        if let i = state.levels.lastIndex(where: { $0.ordered && indent < $0.indent + 2 && indent > $0.indent - 2 }) {
            state.levels.removeLast(state.levels.count - i - 1)
        } else {
            state.levels[state.levels.count - 1] = Level(indent: indent, ordered: true)
        }
        return true
    }

    private func check(_ r: Range<Int>) -> Bool? {
        guard r.count >= 3, b[r.lowerBound] == Sign.openSquare, b[r.lowerBound + 2] == Sign.closeSquare else { return nil }
        guard r.count == 3 || b[r.lowerBound + 3].isBlank else { return nil }
        switch b[r.lowerBound + 1] {
        case Sign.space: return false
        case UInt8(ascii: "x"), UInt8(ascii: "X"): return true
        default: return nil
        }
    }

    private func marker(at i: Int, to end: Int) -> Marker? {
        guard i < end else { return nil }
        switch b[i] {
        case Sign.dash, Sign.star, Sign.plus:
            if i + 1 == end || b[i + 1].isBlank { return Marker(after: i + 1) }
            // 띄어 쓰지 않은 "-항목"
            return b[i] == Sign.dash && b.scalar(at: i + 1)?.isHangul == true ? Marker(after: i + 1) : nil
        case 0x30...0x39: return number(at: i, to: end)
        case 0xC2: return b.has("·", at: i) && (i + 2 == end || b[i + 2].isBlank) ? Marker(after: i + 2) : nil
        case 0xE2:
            for dot in ["•", "◦", "▪", "‣", "●"] as [StaticString] where b.has(dot, at: i) { return Marker(after: i + 3) }
            return nil
        default: return nil
        }
    }

    /// 세 자리까지만 번호로 본다. "2026. 12. 3." 같은 날짜가 목록이 되지 않게.
    private func number(at i: Int, to end: Int) -> Marker? {
        var k = i, n = 0
        while k < end, k - i < 4, b[k].isDigit {
            n = n * 10 + Int(b[k] - 0x30)
            k += 1
        }
        guard k - i <= 3, k < end, b[k] == Sign.dot || b[k] == Sign.closeRound else { return nil }
        guard k + 1 == end || b[k + 1].isBlank || b.scalar(at: k + 1)?.isHangul == true else { return nil }
        return Marker(number: n, after: k + 1)
    }
}
