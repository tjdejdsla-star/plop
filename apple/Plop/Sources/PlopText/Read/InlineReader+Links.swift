/// 링크와 그림, 그냥 적힌 주소.
nonisolated extension InlineReader {
    mutating func open(_ i: Int, picture: Bool) -> Int? {
        // [^1] 은 각주 번호다
        if !picture, i + 1 < b.count, b[i + 1] == UInt8(ascii: "^"), let end = (i + 2..<min(b.count, i + 24)).first(where: { b[$0] == Sign.closeSquare }), end > i + 2 {
            push(b.text(i + 2..<end), own: .raised)
            return end + 1
        }
        brackets.append(Bracket(node: nodes.count, at: i, picture: picture, pictures: pictures.count))
        let n = picture ? 2 : 1
        nodes.append(Node(range: out.count..<out.count + n, sealed: true))
        out.append(contentsOf: UnsafeBufferPointer(rebasing: b[i..<i + n]))
        return i + n
    }

    mutating func close(_ i: Int) -> Int? {
        guard let top = brackets.popLast() else { return nil }
        let blocked = brackets.count < dead && !top.picture
        dead = min(dead, brackets.count)
        guard !blocked else { return nil }
        let after = i + 1
        if after < b.count, b[after] == Sign.openRound {
            if let d = destination(after + 1) {
                attach(top, d.target)
                return d.next
            }
            // 주소가 아직 다 오지 않았다. 이름만 보인다
            if growing, !b.contains(Sign.closeRound, in: after..<b.count), !b.contains(Sign.newline, in: after..<b.count) {
                nodes[top.node].range = 0..<0
                return b.count
            }
        }
        let label = top.at + (top.picture ? 2 : 1)..<i
        if after < b.count, b[after] == Sign.openSquare, let end = (after + 1..<min(b.count, after + 200)).first(where: { b[$0] == Sign.closeSquare }) {
            if let target = lookUp(end == after + 1 ? label : after + 1..<end) {
                attach(top, target)
                return end + 1
            }
        } else if let target = lookUp(label) {
            attach(top, target)
            return after
        }
        return nil
    }

    private mutating func lookUp(_ name: Range<Int>) -> String? {
        guard !name.isEmpty, name.count < 200 else { return nil }
        let target = refs.isEmpty ? nil : refs[b.text(name).lowercased()]
        if target == nil { missing = true }
        return target
    }

    private mutating func attach(_ top: Bracket, _ target: String) {
        nodes[top.node].range = 0..<0
        if top.picture {
            let alt = nodes[top.node...].reduce(into: "") { $0 += $1.kind == .text ? String(decoding: out[$1.range], as: UTF8.self) : "" }
            nodes.removeLast(nodes.count - top.node)
            while let last = links.last, last.from >= top.node { links.removeLast() }
            if !target.isEmpty { pictures.append(.init(source: target, alt: alt)) }
            return
        }
        guard !target.isEmpty else { return }
        let inside = nodes[top.node...].reduce(into: "") { $0 += String(decoding: out[$1.range], as: UTF8.self) }
        if inside.isEmpty, pictures.count > top.pictures {
            pictures[pictures.count - 1].link = target
            return
        }
        if inside.isEmpty || inside == target {
            nodes.removeLast(nodes.count - top.node - 1)
            push(Address.short(target), sealed: true)
        }
        nodes[nodes.count - 1].sealed = true
        links.append(Link(from: top.node, to: nodes.count, target: target))
        dead = brackets.count
    }

    /// 괄호 안의 주소. 빈칸이 든 파일 이름도 받아 준다.
    private mutating func destination(_ start: Int) -> (target: String, next: Int)? {
        guard start >= noRound else { return nil }
        var i = start, deep = 0, seen = false
        let stop = min(b.count, start + 2_048)
        while i < stop, b[i] != Sign.newline {
            switch b[i] {
            case Sign.back: i += 1
            case Sign.openRound: deep += 1
            case Sign.closeRound:
                if deep == 0 { return Self.target(b, b.trimmed(start..<i)).map { ($0, i + 1) } }
                deep -= 1
                seen = true
            default: break
            }
            i += 1
        }
        if !seen { noRound = i }
        return nil
    }

    /// 주소 뒤에 붙은 "설명"을 뗀다.
    static func target(_ b: Bytes, _ r: Range<Int>) -> String? {
        guard !r.isEmpty else { return "" }
        if b[r.lowerBound] == Sign.less, let end = r.first(where: { b[$0] == Sign.greater }) { return b.text(r.lowerBound + 1..<end) }
        var end = r.upperBound
        let quote = b[end - 1]
        if quote == UInt8(ascii: "\"") || quote == UInt8(ascii: "'") || quote == Sign.closeRound,
           let gap = r.dropLast(2).last(where: { b[$0].isBlank && (b[$0 + 1] == quote || (quote == Sign.closeRound && b[$0 + 1] == Sign.openRound)) }) {
            end = gap
        }
        return b.text(b.trimmed(r.lowerBound..<end)).replacing("\\", with: "")
    }

    // MARK: 그냥 적힌 주소

    mutating func address(_ i: Int) -> Int? {
        let web = b.has("https://", at: i) ? 8 : b.has("http://", at: i) ? 7 : b.has("www.", at: i) ? 4 : 0
        guard web > 0, i + web < b.count, b.scalar(before: i)?.isLatinWord != true else { return nil }
        let end = addressEnd(from: i + web)
        guard end > i + web else { return nil }
        let text = b.text(i..<end)
        nodes.append(Node(range: out.count..<out.count, sealed: true))
        let from = nodes.count
        push(Address.short(text), sealed: true)
        links.append(Link(from: from, to: nodes.count, target: web == 4 ? "https://" + text : text))
        return end
    }

    private func addressEnd(from start: Int) -> Int {
        var i = start, round = 0, square = 0, host = true
        loop: while i < b.count {
            let c = b[i]
            switch c {
            case 0...0x20, Sign.less, Sign.greater, Sign.star, Sign.tick, Sign.bar, Sign.back, UInt8(ascii: "\""): break loop
            case Sign.slash, UInt8(ascii: "?"), Sign.hash: host = false
            case Sign.openRound: round += 1
            case Sign.closeRound: if round == 0 { break loop } else { round -= 1 }
            case Sign.openSquare: square += 1
            case Sign.closeSquare: if square == 0 { break loop } else { square -= 1 }
            case 0x80...:
                guard !host, let s = b.scalar(at: i), s.isWordPart, !isParticle(at: i) else { break loop }
            default: break
            }
            i += 1
        }
        while i > start, ".,;:!?'~_-".utf8.contains(b[i - 1]) { i -= 1 }
        return i
    }

    /// 주소에 바로 붙은 조사인가("https://a.com/b를"). 앞이 영어 글자나 숫자면 한글은 주소가 아니다.
    private func isParticle(at i: Int) -> Bool {
        guard let before = b.scalar(before: i) else { return true }
        if before.isLatinWord { return true }
        guard before.value < 0x80 else { return false }
        var word = "", k = i
        while word.count < 3, let s = b.scalar(at: k), s.isHangul {
            word.unicodeScalars.append(s)
            k += 3
        }
        return ["을", "를", "이", "가", "은", "는", "에", "의", "로", "와", "과", "도", "만", "에서", "으로", "에는", "부터", "까지"].contains(word)
    }

    /// name@host.com
    mutating func mail(_ i: Int) -> Int? {
        guard let last = nodes.last, last.kind == .text, !last.sealed else { return nil }
        var from = last.range.upperBound
        let floor = max(last.range.lowerBound, from - 64)
        while from > floor, out[from - 1].isWord || "._%+-".utf8.contains(out[from - 1]) { from -= 1 }
        var end = i + 1, dot = false
        while end < b.count, end - i < 120, b[end].isWord || b[end] == Sign.dot || b[end] == Sign.dash {
            if b[end] == Sign.dot, end + 2 < b.count, b[end + 1].isLetter, b[end + 2].isLetter { dot = true }
            end += 1
        }
        while end > i, !b[end - 1].isWord { end -= 1 }
        guard dot, from < last.range.upperBound else { return nil }
        let text = String(decoding: out[from..<last.range.upperBound], as: UTF8.self) + b.text(i..<end)
        nodes[nodes.count - 1].range = last.range.lowerBound..<from
        nodes[nodes.count - 1].sealed = true
        push(text, sealed: true)
        links.append(Link(from: nodes.count - 1, to: nodes.count, target: "mailto:" + text))
        return end
    }
}

/// 보이는 주소.
nonisolated enum Address {
    /// 앞의 https:// 와 끝의 / 를 떼고, 길면 사이트 이름과 끝만 남긴다.
    static func short(_ whole: String) -> String {
        var s = whole[...]
        for head in ["https://", "http://", "mailto:", "www."] where s.hasPrefix(head) { s = s.dropFirst(head.count) }
        if s.hasSuffix("/") { s = s.dropLast() }
        guard !s.isEmpty else { return whole }
        var text = String(s)
        if text.contains("%"), let plain = text.removingPercentEncoding, !plain.contains(where: \.isNewline) { text = plain }
        guard text.count > 48, let slash = text.firstIndex(of: "/") else { return text }
        let site = text[..<slash]
        let path = text[slash...].prefix { $0 != "?" && $0 != "#" }
        let last = path.split(separator: "/").last.map(String.init) ?? ""
        guard !last.isEmpty else { return site + "/…" }
        let tail = last.count > 28 ? last.prefix(27) + "…" : last[...]
        return path.count(where: { $0 == "/" }) > 1 ? "\(site)/…/\(tail)" : "\(site)/\(tail)"
    }
}
