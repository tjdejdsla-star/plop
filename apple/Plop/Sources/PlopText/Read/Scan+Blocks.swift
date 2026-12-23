import Foundation

/// 한 줄이나 여러 줄로 된 덩이: 제목, 가름줄, 코드, 수식, 강조, 접히는 곳.
nonisolated extension Scan {
    // MARK: 제목과 가름줄

    mutating func heading(_ l: Line) -> Bool {
        let n = b.run(at: l.first, to: l.end)
        guard n <= 6 else { return false }
        let after = l.first + n
        // "#태그"는 글이고, "##제목"은 띄어 쓰는 것을 잊은 제목이다
        guard after == l.end || b[after].isBlank || n > 1 else { return false }
        flush()
        state.levels = []
        var r = b.trimmed(after..<l.end)
        while !r.isEmpty, b[r.upperBound - 1] == Sign.hash { r = r.lowerBound..<r.upperBound - 1 }
        head(level: min(n, 4), b.trimmed(r), tail: l.next == b.count)
        state.offset = l.next
        return true
    }

    private mutating func head(level: Int, _ r: Range<Int>, tail: Bool) {
        let text = inline(r, tail: tail).text
        guard !text.isEmpty else { return }
        let plain = Inline(text.pieces.map { Piece($0.text, $0.style.subtracting(.bold), link: $0.link) })
        if let f = state.fold, f.level > 0, level <= f.level { state.fold = nil }
        let folds = state.fold == nil && Self.isAside(plain.plain)
        add(.heading(.init(level: level, text: plain, folds: folds)))
        if folds { state.fold = Fold(id: blocks.count - 1, level: level) }
    }

    /// 읽는 사람 대부분에게 필요 없는 기술 메모인가. 결과 글의 약속이라 접어 둔다.
    static func isAside(_ title: String) -> Bool {
        guard title.utf8.count < 60 else { return false }
        let words = title.split(separator: " ").map(String.init)
        let joined = words.joined()
        let about = ["기술", "개발", "코드", "자세한"], what = ["메모", "기록", "설명", "내용", "노트"]
        if about.contains(where: { a in what.contains { joined.contains(a + $0) } }) { return true }
        return ["바꾼코드", "바꾼파일", "고친코드", "고친파일"].contains { joined.contains($0) } || ["코드목록", "파일목록", "코드자리", "파일자리"].contains(joined)
    }

    /// 밑줄(===)을 그어 만든 제목.
    mutating func underlined(_ l: Line) -> Bool {
        guard l.range.count >= 3, b.only(l.range, { $0 == Sign.equal }) else { return false }
        if open.active, case .paragraph = open.kind {
            open.active = false
            let text = inline(open.bytes).text
            if !text.isEmpty { add(.heading(.init(level: 1, text: text))) }
        }
        state.offset = l.next
        return true
    }

    mutating func rule(_ l: Line) -> Bool {
        let c = b[l.first]
        guard c != Sign.plus, l.range.count >= 3, b.only(l.range, { $0 == c || $0.isBlank }), l.range.count(where: { b[$0] == c }) >= 3 else { return false }
        flush()
        state.levels = []
        if c == Sign.dash, blocks.isEmpty, state.offset == 0, let end = frontMatter(from: l.next) {
            state.offset = end
            return true
        }
        add(.rule)
        state.offset = l.next
        return true
    }

    /// 글 머리의 설정 묶음(--- 이름: 값 ---). 읽는 글이 아니라 건너뛴다.
    private func frontMatter(from start: Int) -> Int? {
        var i = start
        for n in 0..<60 where i < b.count {
            let l = line(at: i)
            if l.range.count == 3, b.has("---", at: l.first) { return n > 0 ? l.next : nil }
            guard l.isBlank || l.indent > 0 || b[l.first] == Sign.dash || b.contains(Sign.colon, in: l.range) else { return nil }
            i = l.next
        }
        return nil
    }

    // MARK: 코드

    mutating func fence(_ l: Line) -> Bool {
        let c = b[l.first], n = b.run(at: l.first, to: l.end)
        let info = b.trimmed(l.first + n..<l.end)
        guard n >= 3, c == Sign.wave || !b.contains(Sign.tick, in: info) else { return false }
        flush()
        let depth = settle(l.indent)
        let language = b.text(info).split(whereSeparator: { " ,{:".contains($0) }).first.map(String.init)
        let body = inside(from: l.next, sign: c, count: n, indent: l.indent, quote: l.quote, nests: ["md", "markdown"].contains(language?.lowercased()))
        state.offset = body.next
        put(body.text, language: language, open: !body.closed && growing, depth: depth)
        return true
    }

    private func inside(from start: Int, sign: UInt8, count n: Int, indent: Int, quote: Int, nests: Bool) -> (text: String, closed: Bool, next: Int) {
        var i = start, end = start, deep = 0, lines: [Range<Int>] = [], plain = indent == 0 && quote == 0
        while i < b.count {
            let l = line(at: i)
            if quote > 0, l.quote < quote { return (join(lines), false, i) }
            let run = l.isBlank || b[l.first] != sign ? 0 : b.run(at: l.first, to: l.end)
            let bare = l.first + run == l.end
            if run >= n, bare, deep == 0 || n > 3 { return (plain ? chunk(start..<end) : join(lines), true, l.next) }
            // 코드 안에 적은 코드 표시("```js" … "```")는 짝을 세며 지나간다
            if nests, run >= 3 { deep += bare && deep > 0 ? -1 : 1 }
            // 닫는 표시를 쓰다 만 끝 줄은 보이지 않게 둔다
            if growing, l.next == b.count, run > 0, run < n, bare { break }
            let raw = b.lineEnd(i)
            end = raw
            if plain, raw > i, b[raw - 1] == 0x0D { plain = false }
            lines.append(strip(i..<raw, indent: indent, quote: quote))
            i = l.next
        }
        return (plain ? chunk(start..<max(start, end)) : join(lines), false, b.count)
    }

    /// 여는 줄만큼의 들여쓰기와 인용 표시를 뺀 줄.
    private func strip(_ r: Range<Int>, indent: Int, quote: Int) -> Range<Int> {
        var i = r.lowerBound, quotes = 0, columns = 0, end = r.upperBound
        if end > i, b[end - 1] == 0x0D { end -= 1 }
        while i < end, quotes < quote {
            if b[i] == Sign.greater {
                quotes += 1
                if i + 1 < end, b[i + 1] == Sign.space { i += 1 }
            } else if !b[i].isBlank { break }
            i += 1
        }
        while i < end, columns < indent, b[i].isBlank {
            columns += b[i] == Sign.tab ? 4 : 1
            i += 1
        }
        return i..<end
    }

    private func chunk(_ r: Range<Int>) -> String { b.text(r) }

    private func join(_ lines: [Range<Int>]) -> String {
        var out: [UInt8] = []
        for (i, r) in lines.enumerated() {
            if i > 0 { out.append(Sign.newline) }
            out.append(contentsOf: UnsafeBufferPointer(rebasing: b[r]))
        }
        return String(decoding: out, as: UTF8.self)
    }

    private mutating func put(_ text: String, language: String?, open: Bool, depth: Int) {
        guard text.contains(where: { !$0.isWhitespace }) else { return }
        switch language?.lowercased() ?? "" {
        case "mermaid" where !open:
            if let chart = Chart.read(text) { return add(.chart(chart), depth: depth) }
        case "flow", "diagram", "steps", "구조도", "흐름도":
            if let steps = Block.Step.read(text) { return add(.steps(steps), depth: depth) }
            return add(.code(.init(text: text, open: open)), depth: depth)
        case "math", "latex", "tex", "katex":
            if text.contains("\\") || text.contains("^") { return add(.math(Formula.plain(text)), depth: depth) }
        default: break
        }
        add(.code(.init(language: language, text: text, open: open)), depth: depth)
    }

    /// 네 칸 들여 쓴 코드. 목록 안에서는 들여쓰기가 딸린 글을 뜻하므로 보지 않는다.
    mutating func indented(_ l: Line) -> Bool {
        guard l.indent >= 4, state.gap, state.levels.isEmpty, !open.active, l.quote == 0 else { return false }
        var lines: [Range<Int>] = [], i = state.offset, solid = 0, end = i
        while i < b.count {
            let k = line(at: i)
            guard k.isBlank || k.indent >= 4 else { break }
            lines.append(strip(i..<b.lineEnd(i), indent: 4, quote: 0))
            i = k.next
            if !k.isBlank { (solid, end) = (lines.count, i) }
        }
        add(.code(.init(text: join(Array(lines[..<solid])), open: growing && end == b.count)))
        state.offset = end
        return true
    }

    // MARK: 수식

    /// $$ … $$ 와 \[ … \]
    mutating func formula(_ l: Line) -> Bool {
        let dollar = b.has("$$", at: l.first)
        guard dollar || b.has("\\[", at: l.first), l.first >= noFormula else { return false }
        let close: StaticString = dollar ? "$$" : "\\]"
        var i = l.first + 2, stop: Int?
        let limit = min(b.count, i + 20_000)
        while i < limit, stop == nil {
            if b.has(close, at: i) { stop = i } else { i += 1 }
        }
        guard stop != nil || (growing && limit == b.count) else {
            noFormula = limit
            return false
        }
        let end = stop ?? b.count, rest = min(end + 2, b.count), after = b.lineEnd(rest)
        let alone = b.trimmed(rest..<max(rest, after)).isEmpty
        // 한 줄 안에서 글과 섞인 것("$$a$$ 이다")은 문단이 읽는다
        guard alone || end > l.end else { return false }
        flush()
        let text = Formula.plain(b.text(l.first + 2..<end))
        if !text.isEmpty { add(.math(text), depth: settle(l.indent)) }
        // 닫은 뒤에 남은 글("$$ 입니다")은 다음 줄처럼 읽는다
        state.offset = alone ? min(after + 1, b.count) : rest
        return true
    }

    // MARK: 강조와 참조

    /// > [!주의] …
    mutating func callout(_ l: Line) -> Bool {
        guard l.quote > 0, !open.active, b.has("[!", at: l.first), let close = (l.first..<min(l.end, l.first + 40)).first(where: { b[$0] == Sign.closeSquare }) else { return false }
        let name = b.text(b.trimmed(l.first + 2..<close)).lowercased()
        guard let (kind, label) = Self.callouts[name] else { return false }
        begin(.callout(kind, label), depth: 0)
        let rest = b.trimmed(close + 1..<l.end)
        if !rest.isEmpty { take(rest) }
        state.offset = l.next
        return true
    }

    private static let callouts: [String: (Block.Callout.Kind, String?)] = [
        "핵심": (.key, nil), "요약": (.key, nil), "important": (.key, nil),
        "주의": (.warn, nil), "경고": (.warn, nil), "warning": (.warn, nil), "caution": (.warn, nil), "danger": (.warn, nil),
        "팁": (.tip, nil), "tip": (.tip, nil),
        "참고": (.note, nil), "note": (.note, nil), "info": (.note, nil),
    ]

    /// [이름]: 주소 — 읽는 글이 아니라 링크의 주소표다. [^1]: 글 은 각주다.
    mutating func definition(_ l: Line) -> Bool {
        guard !open.active, let close = (l.first..<min(l.end, l.first + 200)).first(where: { b[$0] == Sign.closeSquare }),
              close + 1 < l.end, b[close + 1] == Sign.colon else { return false }
        let name = b.text(l.first + 1..<close)
        let rest = b.trimmed(close + 2..<l.end)
        if name.hasPrefix("^") {
            begin(.paragraph, depth: 0)
            take(l.first..<close + 1)
            open.bytes.append(Sign.space)
            open.bytes.append(contentsOf: UnsafeBufferPointer(rebasing: b[rest]))
        } else {
            guard let target = InlineReader.target(b, rest) else { return false }
            state.refs[name.lowercased()] = target
        }
        state.offset = l.next
        return true
    }
}
