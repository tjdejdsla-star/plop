/// 표와 태그로 적은 줄.
nonisolated extension Scan {
    // MARK: 표

    /// | 로 시작하는 줄들. 가름 줄(|---|)이 없어도 표로 본다.
    mutating func table(_ l: Line) -> Bool {
        guard l.range.count(where: { b[$0] == Sign.bar }) >= 2 || (growing && l.next == b.count) else { return looseTable(l) }
        if open.active, l.next < b.count {
            // 글 가운데의 "|x| < 3" 은 표가 아니다
            let next = line(at: l.next)
            guard dashes(next) != nil || (!next.isBlank && b[next.first] == Sign.bar) else { return false }
        }
        return rows(from: l)
    }

    /// 앞뒤 | 를 뺀 표("이름 | 값"). 다음 줄이 가름 줄일 때만 표다.
    mutating func looseTable(_ l: Line) -> Bool {
        guard b.contains(Sign.bar, in: l.range), l.next < b.count else { return false }
        let next = line(at: l.next)
        guard next.quote == l.quote, dashes(next) != nil else { return false }
        return rows(from: l)
    }

    /// 가름 줄이면 칸마다 그은 줄의 가장 짧은 길이. 아니면 nil.
    private func dashes(_ l: Line) -> Int? {
        guard l.range.count >= 2, b.contains(Sign.dash, in: l.range), b.contains(Sign.bar, in: l.range),
              b.only(l.range, { $0 == Sign.dash || $0 == Sign.bar || $0 == Sign.colon || $0.isBlank }) else { return nil }
        return cells(l.range).map { r in r.count { b[$0] == Sign.dash } }.min()
    }

    private mutating func rows(from first: Line) -> Bool {
        flush()
        let depth = settle(first.indent)
        var rows: [[Inline]] = [], head: [Inline]?, align: [Block.Table.Align?] = [], l = first
        while true {
            let second = rows.count == 1 && head == nil
            // "| - | - |" 처럼 없다는 뜻으로 적은 줄은 가름 줄이 아니다
            if let n = dashes(l), second || n >= 2 {
                if second {
                    head = rows.removeFirst()
                    align = cells(l.range).map(alignment)
                }
            } else {
                rows.append(cells(l.range).map { inline($0, tail: l.next == b.count).text })
            }
            state.offset = l.next
            guard l.next < b.count else { break }
            l = line(at: l.next)
            guard !l.isBlank, l.quote == first.quote, b.contains(Sign.bar, in: l.range) else {
                held = growing && l.next == b.count && b.last != Sign.newline
                break
            }
        }
        add(.table(tidy(head, rows, align)), depth: depth)
        return true
    }

    /// 모자란 칸은 채우고, 줄마다 달린 빈 끝 칸은 버린다.
    private func tidy(_ head: [Inline]?, _ rows: [[Inline]], _ align: [Block.Table.Align?]) -> Block.Table {
        let all = [head ?? []] + rows
        let wide = all.lazy.map { ($0.lastIndex { !$0.isEmpty } ?? -1) + 1 }.max() ?? 0
        let n = min(max(wide, head?.count ?? 0), 64)
        let fit = { (r: [Inline]) in r.count >= n ? Array(r[..<n]) : r + Array(repeating: Inline(), count: n - r.count) }
        return Block.Table(head: head.map(fit), rows: rows.map(fit), align: Array((align + Array(repeating: nil, count: n)).prefix(n)))
    }

    private func alignment(_ r: Range<Int>) -> Block.Table.Align? {
        guard !r.isEmpty else { return nil }
        switch (b[r.lowerBound] == Sign.colon, b[r.upperBound - 1] == Sign.colon) {
        case (true, true): return .center
        case (false, true): return .trailing
        case (true, false): return .leading
        default: return nil
        }
    }

    /// 한 줄의 칸들. 코드 표시(`a|b`) 안의 | 와 \| 는 칸을 나누지 않는다.
    private func cells(_ r: Range<Int>) -> [Range<Int>] {
        var out: [Range<Int>] = [], start = r.lowerBound, i = start
        if i < r.upperBound, b[i] == Sign.bar { (start, i) = (i + 1, i + 1) }
        while i < r.upperBound {
            switch b[i] {
            case Sign.back: i += 2
            case Sign.tick:
                let n = b.run(at: i, to: r.upperBound)
                i = closing(n, from: i + n, to: r.upperBound) ?? i + n
            case Sign.bar:
                out.append(b.trimmed(start..<i))
                i += 1
                start = i
            default: i += 1
            }
        }
        if start < r.upperBound, !b.trimmed(start..<r.upperBound).isEmpty { out.append(b.trimmed(start..<r.upperBound)) }
        return out
    }

    /// 같은 수의 ` 로 닫는 자리의 바로 뒤. 멀리 있으면 그만 찾는다.
    private func closing(_ n: Int, from: Int, to end: Int) -> Int? {
        var i = from
        let stop = min(end, from + 400)
        while i < stop {
            guard b[i] == Sign.tick else { i += 1; continue }
            let m = b.run(at: i, to: end)
            if m == n { return i + m }
            i += m
        }
        return nil
    }

    // MARK: 태그로 적은 줄

    /// 설명문(<!-- -->)과 접는 곳(<details>), 그림. 뜻 없는 감싸개는 버리고 안의 글만 읽는다.
    mutating func html(_ l: Line) -> Bool {
        if b.has("<!--", at: l.first) {
            var i = l.first + 4
            while i < b.count, !b.has("-->", at: i) { i += 1 }
            let rest = min(i + 3, b.count)
            state.offset = b.trimmed(rest..<max(rest, b.lineEnd(rest))).isEmpty ? min(b.lineEnd(rest) + 1, b.count) : rest
            return true
        }
        let line = b.text(l.first..<min(l.end, l.first + 400)).lowercased()
        if line.hasPrefix("<details") {
            flush()
            state.levels = []
            // <summary> 가 오면 그 글이 머리가 된다
            if !line.contains("<summary") { state.offset = l.next; return true }
        }
        if line.hasPrefix("</details") {
            flush()
            if state.fold?.level == 0 { state.fold = nil }
            state.offset = l.next
            return true
        }
        if line.contains("<summary") {
            flush()
            let text = inline(l.range, tail: l.next == b.count).text
            state.fold = nil
            add(.heading(.init(level: 4, text: text.isEmpty ? "자세히" : Inline(text.pieces.map { Piece($0.text, $0.style.subtracting(.bold)) }), folds: true)))
            state.fold = Fold(id: blocks.count - 1, level: 0)
            state.offset = l.next
            return true
        }
        if line.hasPrefix("<hr") {
            flush()
            add(.rule)
            state.offset = l.next
            return true
        }
        return false
    }
}
