import Foundation
import Observation

/// 글 안에서 찾기. 찾을 말을 넣으면 화면 밖에서 훑어, 맞는 자리와 지금 보는 자리를 알려 준다.
///
///     @State private var finder = Finder()
///     Page(writing, finder: finder)
///     finder.look(for: "합계", in: writing)
///     finder.next()                    // 화면이 그 자리로 간다
@Observable
public final class Finder {
    /// 찾은 자리 하나.
    public nonisolated struct Hit: Sendable, Hashable {
        public let block: Int
        /// 표의 몇 번째 칸, 코드의 몇 번째 줄. 그 밖은 0.
        public let place: Int
        /// 그 글에서의 자리(UTF-16)
        public let range: Range<Int>
    }

    public private(set) var words = ""
    public private(set) var hits: [Hit] = []
    /// 지금 보는 것이 몇 번째인가.
    public private(set) var index = 0

    public var current: Hit? { hits.indices.contains(index) ? hits[index] : nil }

    /// 몇 번째로 옮겨 갔는가. 찾은 곳이 하나뿐이어도 "다음"을 누르면 다시 그리로 가야 한다.
    private(set) var turn = 0
    @ObservationIgnored private var reached = 0
    @ObservationIgnored private var work: Task<Void, Never>?
    private var groups: [Int: [Hit]] = [:]

    public init() {}

    public func look(for words: String, in writing: Writing) {
        self.words = words
        work?.cancel()
        guard !words.isEmpty else {
            (hits, groups, index) = ([], [:], 0)
            return
        }
        work = Task {
            let found = await Self.search(words, in: writing.blocks)
            guard !Task.isCancelled else { return }
            groups = Dictionary(grouping: found, by: \.block)
            hits = found
            index = 0
            turn += 1
        }
    }

    public func next() { move(1) }
    public func previous() { move(-1) }

    private func move(_ step: Int) {
        guard !hits.isEmpty else { return }
        index = (index + step + hits.count) % hits.count
        turn += 1
    }

    /// 지금 보는 찾은 글을 가진 줄이 굴려야 하면 자신을 건넨다. 여기서 `turn` 을 읽어 두어야 "다음"을 눌렀을 때 줄이 다시 묻는다.
    func calls(_ isHere: Bool) -> Finder? { turn != reached && isHere ? self : nil }

    /// 옮겨 갈 때마다 한 번만 참이다. 찾은 줄이 화면 밖에 나갔다 다시 만들어져도 읽는 사람을 끌고 가지 않는다.
    func claim() -> Bool {
        guard reached != turn else { return false }
        reached = turn
        return true
    }

    /// 찾기가 끝날 때까지 기다린다.
    public func settled() async { await work?.value }

    func hits(in blocks: [Block]) -> [Hit] {
        groups.isEmpty ? [] : blocks.flatMap { groups[$0.id] ?? [] }
    }

    @concurrent nonisolated static func search(_ words: String, in blocks: [Block]) async -> [Hit] {
        var out: [Hit] = []
        for block in blocks {
            if Task.isCancelled { return [] }
            for (place, text) in block.places.enumerated() {
                out += Self.ranges(of: words, in: text).map { Hit(block: block.id, place: place, range: $0) }
            }
            if out.count > 5_000 { break }
        }
        return out
    }

    /// 대소문자와 전각·반각을 가리지 않는다.
    nonisolated static func ranges(of words: String, in text: String) -> [Range<Int>] {
        var out: [Range<Int>] = [], from = text.startIndex
        while from < text.endIndex, let r = text.range(of: words, options: [.caseInsensitive, .widthInsensitive, .diacriticInsensitive], range: from..<text.endIndex) {
            out.append(r.lowerBound.utf16Offset(in: text)..<r.upperBound.utf16Offset(in: text))
            from = r.isEmpty ? text.index(after: r.lowerBound) : r.upperBound
        }
        return out
    }
}

nonisolated extension Block {
    /// 찾을 글들. 표는 칸마다, 코드는 줄마다 나눈다.
    var places: [String] {
        switch body {
        case .heading(let h): [h.text.plain]
        case .paragraph(let t), .item(_, let t): [t.plain]
        case .callout(let c): [c.text.plain]
        case .code(let c): c.text.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        case .table(let t):
            ((t.head.map { [$0] } ?? [Array(repeating: Inline(), count: t.columns)]) + t.rows).flatMap { row in (0..<t.columns).map { $0 < row.count ? row[$0].plain : "" } }
        case .picture(let p): [p.caption ?? ""]
        case .steps(let s): s.flatMap(\.texts).map(\.plain)
        case .math(let s): [s]
        case .chart, .rule: []
        }
    }
}
