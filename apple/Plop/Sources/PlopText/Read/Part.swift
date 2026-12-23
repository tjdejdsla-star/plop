/// 화면이 한 줄로 다루는 조각. 이어지는 제목·문단·목록은 몇 개씩 모아 한 덩어리로 그린다.
/// 그래야 여러 문단에 걸쳐 고르고 복사할 수 있고, 긴 글에서는 보이는 조각만 앉힌다.
nonisolated struct Part: Sendable, Identifiable, Equatable {
    /// 첫 덩이의 번호. 글이 늘어나도 바뀌지 않는다.
    var id: Int { blocks[0].id }
    let blocks: [Block]
    /// 이 조각이 끝나는 자리(덩이 목록에서)
    let end: Int
    /// 위쪽 사이. 본문 글자 크기의 몇 배.
    let above: Double

    var under: Int? { blocks[0].under }
    var isProse: Bool { blocks[0].isProse }

    /// 한 조각의 글(바이트)과 덩이 수. 화면 하나를 조금 넘는 길이다.
    private static let bytes = 3_000, most = 24

    /// 덩이를 조각으로 묶는다. 앞에서 `keep` 번째까지 그대로라면 그 조각들은 다시 만들지 않는다.
    static func group(_ blocks: [Block], keeping old: [Part] = [], until keep: Int = 0) -> [Part] {
        var parts = old
        while let last = parts.last, last.end >= keep || last.end > blocks.count { parts.removeLast() }
        var i = parts.last?.end ?? 0
        while i < blocks.count {
            let first = blocks[i]
            if case .rule = first.body, hidesRule(at: i, in: blocks) {
                i += 1
                continue
            }
            var end = i + 1
            if first.isProse {
                var size = first.weight
                while end < blocks.count, end - i < most, size < bytes, blocks[end].joins(first) {
                    size += blocks[end].weight
                    end += 1
                }
            }
            parts.append(Part(blocks: Array(blocks[i..<end]), end: end, above: parts.isEmpty ? 0 : Rhythm.gap(from: blocks[i - 1], to: first)))
            i = end
        }
        return parts
    }

    /// 제목 옆이나 글의 처음과 끝에 그은 줄은 그리지 않는다. 제목이 이미 자리를 나눈다.
    private static func hidesRule(at i: Int, in blocks: [Block]) -> Bool {
        guard i > 0, i + 1 < blocks.count else { return true }
        switch (blocks[i - 1].body, blocks[i + 1].body) {
        case (.heading, _), (_, .heading), (.rule, _): return true
        default: return false
        }
    }
}

nonisolated extension Block {
    /// 한 덩어리의 글로 이어 그릴 수 있는가.
    var isProse: Bool {
        switch body {
        case .heading(let h): !h.folds
        case .paragraph, .item: true
        default: false
        }
    }

    func joins(_ first: Block) -> Bool { isProse && quote == first.quote && under == first.under }

    var weight: Int {
        switch body {
        case .heading(let h): h.text.weight
        case .paragraph(let t), .item(_, let t): t.weight
        default: 0
        }
    }
}

nonisolated extension Inline {
    var weight: Int { pieces.reduce(0) { $0 + $1.text.utf8.count } }
}

/// 덩이 사이의 세로 사이. 본문 글자 크기의 몇 배로 적는다. 큰 묶음일수록 멀고, 제목은 제 글에 붙는다.
nonisolated enum Rhythm {
    static func gap(from a: Block, to b: Block) -> Double {
        if b.follows { return 0 }
        if case .heading(let h) = b.body {
            if case .heading = a.body { return 0.7 }
            return h.folds ? 1.7 : [2.0, 1.9, 1.5, 1.15][min(max(h.level, 1), 4) - 1]
        }
        if case .heading(let h) = a.body { return h.level == 1 ? 0.8 : solid(b) ? 0.75 : 0.5 }
        if case .rule = a.body { return 1.5 }
        if case .rule = b.body { return 1.5 }
        if solid(a) || solid(b) { return 1.1 }
        if a.quote != b.quote { return 1.0 }
        switch (a.isItem || a.depth > 0, b.isItem) {
        case (true, true): return a.depth == b.depth ? 0.42 : 0.36
        case (_, true): return 0.55
        case (true, false): return b.depth > 0 ? 0.4 : 0.9
        default: return 0.85
        }
    }

    /// 글이 아닌 덩이(표, 코드, 그림)는 숨 쉴 자리가 더 필요하다.
    private static func solid(_ b: Block) -> Bool {
        switch b.body {
        case .code, .table, .picture, .chart, .steps, .callout, .math: true
        default: false
        }
    }
}
