/// 한 문단 안의 꾸밈을 읽는다. 표시(**, `, [ ])를 빼고 꾸밈이 같은 조각으로 나눈다.
/// 표시마다 앞뒤를 끝까지 뒤지지 않게 짝을 쌓아 두고 맞추어, 글 길이에 비례하는 시간만 쓴다.
nonisolated struct InlineReader {
    struct Result {
        var text = Inline()
        var pictures: [Block.Picture] = []
        /// 주소표에 아직 없는 이름을 썼다
        var missing = false
    }

    struct Node {
        enum Kind: UInt8 { case text, star, under, wave, equal }
        var kind = Kind.text
        /// out 안의 자리
        var range: Range<Int>
        /// 이 조각에만 걸리는 꾸밈(코드, 수식)
        var own: Piece.Style = []
        /// 이 자리부터 켜지고 꺼지는 꾸밈
        var on: Piece.Style = [], off: Piece.Style = []
        /// 짝을 찾지 못하고 남은 표시의 수
        var left = 0
        var opens = false, closes = false
        /// 짝이 없으면 글로 보일 표시인가("2**3", "*표는 …")
        var keep = false
        /// 앞뒤를 모두 띄어 쓴 표시("** 굵게 **")
        var loose = false
        /// 뒷글을 이 조각에 잇지 않는다
        var sealed = false
    }

    struct Link {
        var from: Int
        var to: Int
        var target: String
    }

    struct Bracket {
        var node: Int
        var at: Int
        var picture: Bool
        var pictures: Int
    }

    let b: Bytes
    let growing: Bool
    let refs: [String: String]
    var out: [UInt8] = []
    var nodes: [Node] = []
    var links: [Link] = []
    var brackets: [Bracket] = []
    /// 이 수보다 아래의 [ 는 안에 이미 링크가 있어 링크가 될 수 없다
    var dead = 0
    var anchor: (node: Int, target: String)?
    var pictures: [Block.Picture] = []
    var missing = false
    /// ` 가 이어진 자리와 길이, 닫는 자리
    var ticks: [(at: Int, count: Int, close: Int)]?
    var tick = 0
    /// 이 자리까지는 ) 나 > 가 없는 것을 안다
    var noRound = 0, noAngle = 0

    static func read(_ b: Bytes, growing: Bool = false, refs: [String: String] = [:]) -> Result {
        guard !b.isEmpty else { return Result() }
        let n = growing ? b.whole : b.count
        guard (0..<n).contains(where: { isSign(b[$0]) }) else { return Result(text: Inline(b.text(0..<n))) }
        var r = InlineReader(b: UnsafeBufferPointer(rebasing: b[0..<n]), growing: growing, refs: refs)
        r.out.reserveCapacity(n)
        r.scan()
        r.pair()
        return Result(text: Inline(r.pieces()), pictures: r.pictures, missing: r.missing)
    }

    /// 들여다봐야 하는 글자인가. 한글은 여기서 모두 지나간다.
    private static func isSign(_ c: UInt8) -> Bool {
        switch c {
        case 0x0A, 0x21, 0x24, 0x26, 0x2A, 0x3C, 0x3D, 0x40, 0x5B, 0x5C, 0x5D, 0x5F, 0x60, 0x68, 0x77, 0x7E, 0xE2, 0xEF: true
        default: false
        }
    }

    private mutating func scan() {
        var i = 0, start = 0
        while i < b.count {
            guard Self.isSign(b[i]) else { i += 1; continue }
            push(start..<i)
            if let next = sign(at: i) {
                i = next
                start = next
            } else {
                start = i
                i += 1
            }
        }
        push(start..<b.count)
        // 다 오지 않은 그림은 글로도 보이지 않게 한다
        if growing, let p = brackets.first(where: \.picture) { nodes.removeLast(nodes.count - p.node) }
    }

    /// 표시 하나를 읽고 다음 자리를 준다. 그냥 글자면 nil.
    private mutating func sign(at i: Int) -> Int? {
        switch b[i] {
        case Sign.newline: return breakLine(i)
        case Sign.back: return escape(i)
        case Sign.tick: return code(i)
        case Sign.star, Sign.under, Sign.wave, Sign.equal: return mark(i)
        case Sign.openSquare: return open(i, picture: false)
        case Sign.bang: return i + 1 < b.count && b[i + 1] == Sign.openSquare ? open(i, picture: true) : nil
        case Sign.closeSquare: return close(i)
        case Sign.less: return tag(i)
        case Sign.amp: return entity(i)
        case Sign.dollar: return formula(i)
        case Sign.at: return mail(i)
        case UInt8(ascii: "h"), UInt8(ascii: "w"): return address(i)
        case 0xE2: return b.has("\u{200B}", at: i) || b.has("\u{2060}", at: i) ? i + 3 : nil
        case 0xEF: return b.has("\u{FEFF}", at: i) ? i + 3 : nil
        default: return nil
        }
    }

    // MARK: 글 쌓기

    mutating func push(_ r: Range<Int>) {
        guard !r.isEmpty else { return }
        let from = out.count
        out.append(contentsOf: UnsafeBufferPointer(rebasing: b[r]))
        grow(from)
    }

    mutating func push(_ s: String, own: Piece.Style = [], sealed: Bool = false) {
        guard !s.isEmpty else { return }
        let from = out.count
        out.append(contentsOf: s.utf8)
        if own.isEmpty, !sealed { return grow(from) }
        nodes.append(Node(range: from..<out.count, own: own, sealed: true))
    }

    private mutating func grow(_ from: Int) {
        if let last = nodes.last, last.kind == .text, !last.sealed, last.range.upperBound == from {
            nodes[nodes.count - 1].range = last.range.lowerBound..<out.count
        } else {
            nodes.append(Node(range: from..<out.count))
        }
    }

    private mutating func breakLine(_ i: Int) -> Int {
        while let last = nodes.last, last.kind == .text, !last.range.isEmpty, out[last.range.upperBound - 1] == Sign.space {
            nodes[nodes.count - 1].range = last.range.lowerBound..<last.range.upperBound - 1
            nodes[nodes.count - 1].sealed = true
        }
        push(i..<i + 1)
        return i + 1
    }

    // MARK: 굵게, 기울임, 취소

    /// 한국어는 조사가 바로 붙는다("**값(원)**은"). 닫는 표시 앞이 문장부호여도 짝으로 본다.
    private mutating func mark(_ i: Int) -> Int? {
        let c = b[i], n = b.run(at: i, to: b.count), end = i + n
        let before = b.scalar(before: i), after = b.scalar(at: end)
        let gapBefore = before?.isGap ?? true, gapAfter = after?.isGap ?? true
        var node = Node(range: out.count..<out.count + n, left: n)
        switch c {
        case Sign.star where n >= 2:
            node.kind = .star
            let loose = n == 2 && gapBefore && gapAfter && end < b.count
            node.opens = !gapAfter || loose
            node.closes = !gapBefore || (loose && i > 0)
            node.loose = loose
            node.keep = loose || (before?.isLatinWord == true && after?.isLatinWord == true)
        case Sign.wave:
            guard n == 2 else {
                if !growing || end < b.count { push(i..<end) }
                return end
            }
            node.kind = .wave
            node.opens = !gapAfter
            node.closes = !gapBefore
        case Sign.equal:
            // "a == b" 나 "x==y" 는 형광펜이 아니다
            guard n == 2 else { push(i..<end); return end }
            node.kind = .equal
            node.opens = !gapAfter && before?.isLatinWord != true
            node.closes = !gapBefore && after?.isLatinWord != true
            node.keep = true
        default:
            node.kind = c == Sign.star ? .star : .under
            node.opens = !gapAfter && before?.isWordPart != true
            node.closes = !gapBefore && after?.isLatinWord != true
            node.keep = true
            if c == Sign.under, n == 2, isDunder(from: end) { node.opens = false }
        }
        // 끝에서 쓰다 만 표시는 무엇이 될지 몰라 감춘다
        if growing, end == b.count { node.keep = false }
        guard node.opens || node.closes || !node.keep else {
            push(i..<end)
            return end
        }
        out.append(contentsOf: UnsafeBufferPointer(rebasing: b[i..<end]))
        nodes.append(node)
        return end
    }

    /// __init__.py 처럼 이름의 일부인 밑줄
    private func isDunder(from i: Int) -> Bool {
        var k = i
        while k < b.count, b[k].isWord { k += 1 }
        guard k > i, b.has("__", at: k), k + 3 < b.count else { return false }
        return b[k + 2] == Sign.openRound || (b[k + 2] == Sign.dot && b[k + 3].isLetter)
    }

    private mutating func pair() {
        var open: [[Int]] = [[], [], [], []]
        for i in nodes.indices where nodes[i].kind != .text {
            let lane = Int(nodes[i].kind.rawValue) - 1
            if let o = open[lane].last, nodes[o].loose, nodes[i].left == 2 { nodes[i].closes = true }
            while nodes[i].closes, nodes[i].left > 0, let o = open[lane].last {
                let use = min(2, nodes[i].left, nodes[o].left)
                let style: Piece.Style = lane == 3 ? .marked : lane == 2 ? .strike : use == 2 ? .bold : .italic
                nodes[o].on.insert(style)
                nodes[i].off.insert(style)
                nodes[o].left -= use
                nodes[i].left -= use
                // 사이에 낀 다른 표시는 짝을 이룰 수 없다
                for other in open.indices where other != lane {
                    while let t = open[other].last, t > o { open[other].removeLast() }
                }
                if nodes[o].left == 0 { open[lane].removeLast() }
            }
            if nodes[i].opens, nodes[i].left > 0 { open[lane].append(i) }
        }
        guard growing else { return }
        // 아직 닫히지 않은 꾸밈은 끝까지 걸린 것으로 그린다
        for (lane, list) in open.enumerated() {
            for i in list where lane == 0 || lane == 2 || (lane == 1 && nodes[i].left >= 2) {
                nodes[i].on.insert(lane == 2 ? .strike : nodes[i].left >= 2 ? .bold : .italic)
                nodes[i].left = 0
            }
        }
    }

    // MARK: 조각으로

    private func pieces() -> [Piece] {
        var list: [Piece] = [], level = [Int](repeating: 0, count: 8), l = 0
        let links = links.sorted { $0.from < $1.from }
        func turn(_ s: Piece.Style, _ by: Int) {
            guard !s.isEmpty else { return }
            for k in 0..<8 where s.rawValue & (1 << UInt8(k)) != 0 { level[k] = max(0, level[k] + by) }
        }
        for (i, n) in nodes.enumerated() {
            while l < links.count, links[l].to <= i { l += 1 }
            turn(n.off, -1)
            let r = n.kind == .text ? n.range : n.keep ? n.range.lowerBound..<n.range.lowerBound + n.left : 0..<0
            if !r.isEmpty {
                var style = n.own
                for k in 0..<8 where level[k] > 0 { style.insert(Piece.Style(rawValue: 1 << UInt8(k))) }
                let link = l < links.count && links[l].from <= i ? links[l].target : nil
                let text = String(decoding: out[r], as: UTF8.self)
                // 앞 조각을 쥔 채로 이으면 이을 때마다 글을 통째로 베낀다
                if list.last.map({ $0.style == style && $0.link == link }) == true {
                    list[list.count - 1].text += text
                } else {
                    list.append(Piece(text, style, link: link))
                }
            }
            turn(n.on, 1)
        }
        return list
    }
}
