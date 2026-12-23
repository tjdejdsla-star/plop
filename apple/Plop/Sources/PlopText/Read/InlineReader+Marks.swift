import Foundation

/// 한 줄 안의 코드, 수식, 태그, 특수 글자.
nonisolated extension InlineReader {
    // MARK: 코드

    mutating func code(_ i: Int) -> Int? {
        let list = ticks ?? findTicks()
        ticks = list
        while tick < list.count, list[tick].at < i { tick += 1 }
        let n = b.run(at: i, to: b.count), from = i + n
        guard tick < list.count, list[tick].at == i, list[tick].close >= 0 || growing else {
            // 짝 없는 ` 는 글자로 쓴 것이 아니면 버린다
            let alone = b.scalar(before: i)?.isGap ?? true && b.scalar(at: from)?.isGap ?? true
            if alone, n == 1 { push(i..<from) }
            return from
        }
        let to = list[tick].close >= 0 ? list[tick].close : b.count
        var r = from..<to
        if r.count > 2, b[r.lowerBound] == Sign.space, b[r.upperBound - 1] == Sign.space { r = r.lowerBound + 1..<r.upperBound - 1 }
        push(b.text(r).replacing("\n", with: " "), own: .code)
        return list[tick].close >= 0 ? to + n : b.count
    }

    /// 뒤에서부터 훑어 길이가 같은 다음 자리를 적어 둔다. 여는 자리마다 뒤를 뒤지지 않아도 된다.
    private func findTicks() -> [(at: Int, count: Int, close: Int)] {
        var list: [(at: Int, count: Int, close: Int)] = [], i = 0
        while i < b.count, let hit = (i..<b.count).first(where: { b[$0] == Sign.tick }) {
            let n = b.run(at: hit, to: b.count)
            list.append((hit, n, -1))
            i = hit + n
        }
        var next: [Int: Int] = [:]
        for k in list.indices.reversed() {
            list[k].close = next[list[k].count] ?? -1
            next[list[k].count] = list[k].at
        }
        return list
    }

    // MARK: 수식

    mutating func formula(_ i: Int) -> Int? {
        let n = b.has("$$", at: i) ? 2 : 1, from = i + n
        guard from < b.count, b.scalar(at: from)?.isGap == false else { return nil }
        var k = from
        let stop = min(b.count, from + 240)
        while k < stop, !(b[k] == Sign.dollar && b[k - 1] != Sign.back) { k += 1 }
        guard k < stop, k > from, !b[k - 1].isBlank, k + n >= b.count || !b[k + n].isDigit else { return nil }
        let r = from..<k
        // "$5 와 $10" 이나 "$HOME" 은 수식이 아니다
        let short = r.count <= 2 && b.only(r) { $0.isLetter }
        guard short || r.contains(where: { "\\^_={}+<>".utf8.contains(b[$0]) }) else { return nil }
        push(Formula.plain(b.text(r)), own: .math)
        return min(k + n, b.count)
    }

    mutating func escape(_ i: Int) -> Int? {
        guard i + 1 < b.count else { return growing ? i + 1 : nil }
        let c = b[i + 1]
        if c == Sign.newline { return i + 1 }
        if c == Sign.openRound {
            var k = i + 2
            let stop = min(b.count - 1, i + 300)
            while k < stop, !(b[k] == Sign.back && b[k + 1] == Sign.closeRound) { k += 1 }
            if k < stop {
                push(Formula.plain(b.text(i + 2..<k)), own: .math)
                return k + 2
            }
        }
        guard c.isPunctuation else { return nil }
        push(i + 1..<i + 2)
        return i + 2
    }

    // MARK: 태그

    mutating func tag(_ i: Int) -> Int? {
        guard i + 1 < b.count else { return growing ? i + 1 : nil }
        let closing = b[i + 1] == Sign.slash, from = i + (closing ? 2 : 1)
        guard from < b.count, b[from].isLetter || b.has("!--", at: from) else { return nil }
        guard i >= noAngle else { return nil }
        let stop = min(b.count, i + 1_000)
        guard let end = (from..<stop).first(where: { b[$0] == Sign.greater }) else {
            noAngle = stop
            return growing && stop == b.count && b.only(from..<stop, { $0.isWord }) ? b.count : nil
        }
        if b[from] == Sign.bang { return end + 1 }
        var nameEnd = from
        while nameEnd < end, b[nameEnd].isWord { nameEnd += 1 }
        let name = b.text(from..<nameEnd).lowercased()
        if b[nameEnd] == Sign.colon || (b[nameEnd] == Sign.at) { return angleAddress(i + 1..<end) }
        guard nameEnd == end || b[nameEnd].isBlank || b[nameEnd] == Sign.slash else { return nil }
        return apply(name, closing: closing, inside: nameEnd..<end) ? end + 1 : nil
    }

    /// <https://…>
    private mutating func angleAddress(_ r: Range<Int>) -> Int? {
        guard !r.contains(where: { b[$0].isBlank }) else { return nil }
        let text = b.text(r), mail = !text.contains(":") && text.contains("@")
        guard mail || text.hasPrefix("http") || text.hasPrefix("mailto:") else { return nil }
        nodes.append(Node(range: out.count..<out.count, sealed: true))
        push(Address.short(text), sealed: true)
        links.append(Link(from: nodes.count - 1, to: nodes.count, target: mail ? "mailto:" + text : text))
        return r.upperBound + 1
    }

    private mutating func apply(_ name: String, closing: Bool, inside r: Range<Int>) -> Bool {
        switch name {
        case "b", "strong", "h1", "h2", "h3", "h4", "h5", "h6", "summary": turn(.bold, closing)
        case "i", "em", "cite", "var": turn(.italic, closing)
        case "s", "del", "strike": turn(.strike, closing)
        case "code", "kbd", "samp", "tt": turn(.code, closing)
        case "sup": turn(.raised, closing)
        case "sub": turn(.lowered, closing)
        case "mark": turn(.marked, closing)
        case "br": push("\n")
        case "li": if !closing { push(out.isEmpty ? "· " : "\n· ") }
        case "tr", "p", "div": if closing, !out.isEmpty, out.last != Sign.newline { push("\n") }
        case "td", "th": if closing { push("  ") }
        case "a":
            if let a = anchor, closing {
                nodes.append(Node(range: out.count..<out.count, sealed: true))
                links.append(Link(from: a.node, to: nodes.count, target: a.target))
                anchor = nil
            } else if !closing, let to = attribute("href", in: r) {
                anchor = (nodes.count, to)
                nodes.append(Node(range: out.count..<out.count, sealed: true))
            }
        case "img":
            if let source = attribute("src", in: r), !source.isEmpty {
                pictures.append(.init(source: source, alt: attribute("alt", in: r) ?? "", link: anchor?.target))
            }
        case "span", "u", "ins", "small", "big", "font", "center", "ul", "ol", "table", "tbody", "thead", "details", "abbr", "q", "picture", "source",
            "section", "article", "header", "footer", "figure", "figcaption", "nobr", "wbr", "label", "time": break
        default: return false
        }
        return true
    }

    private mutating func turn(_ style: Piece.Style, _ closing: Bool) {
        nodes.append(Node(range: out.count..<out.count, on: closing ? [] : style, off: closing ? style : [], sealed: true))
    }

    private func attribute(_ name: String, in r: Range<Int>) -> String? {
        let text = b.text(r)
        guard let at = text.range(of: name + "=", options: .caseInsensitive) else { return nil }
        let rest = text[at.upperBound...]
        guard let quote = rest.first else { return nil }
        if quote == "\"" || quote == "'" { return rest.dropFirst().prefix { $0 != quote }.description }
        return rest.prefix { !$0.isWhitespace && $0 != "/" }.description
    }

    // MARK: 특수 글자

    mutating func entity(_ i: Int) -> Int? {
        guard let end = (i + 1..<min(b.count, i + 12)).first(where: { b[$0] == UInt8(ascii: ";") }), end > i + 1 else { return nil }
        let name = b.text(i + 1..<end)
        if name.hasPrefix("#") {
            let hex = name.dropFirst().first.map { "xX".contains($0) } ?? false
            guard let code = UInt32(name.dropFirst(hex ? 2 : 1), radix: hex ? 16 : 10), code >= 0x20, let s = Unicode.Scalar(code) else { return nil }
            push(String(Character(s)))
        } else {
            guard let s = Self.entities[name] else { return nil }
            push(s)
        }
        return end + 1
    }

    private static let entities: [String: String] = [
        "amp": "&", "lt": "<", "gt": ">", "quot": "\"", "apos": "'", "nbsp": " ", "ensp": " ", "emsp": " ", "middot": "·", "bull": "•",
        "hellip": "…", "mdash": "—", "ndash": "–", "minus": "−", "larr": "←", "rarr": "→", "uarr": "↑", "darr": "↓", "harr": "↔",
        "rArr": "⇒", "times": "×", "divide": "÷", "plusmn": "±", "le": "≤", "ge": "≥", "ne": "≠", "asymp": "≈", "infin": "∞", "deg": "°",
        "copy": "©", "reg": "®", "trade": "™", "sect": "§", "para": "¶", "lsquo": "‘", "rsquo": "’", "ldquo": "“", "rdquo": "”",
        "laquo": "«", "raquo": "»", "euro": "€", "pound": "£", "yen": "¥", "cent": "¢", "frac12": "½", "frac14": "¼", "frac34": "¾",
        "sup2": "²", "sup3": "³", "micro": "µ", "check": "✓", "star": "☆", "shy": "", "zwnj": "", "zwj": "\u{200D}",
    ]
}
