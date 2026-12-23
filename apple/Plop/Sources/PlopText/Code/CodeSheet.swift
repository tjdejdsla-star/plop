import SwiftUI

/// 그릴 준비가 된 코드. 마흔 줄씩 나누어 보이는 것만 앉힐 수 있게 한다.
nonisolated struct CodeSheet: Sendable {
    struct Chunk: Sendable, Identifiable {
        let id: Int
        let text: Weave
    }

    struct Key: Equatable, Sendable {
        let text: String
        let language: String?
        let setting: Setting
        let hits: [Finder.Hit]
        let current: Finder.Hit?
        /// 앞의 몇 줄만
        let most: Int?
    }

    let chunks: [Chunk]
    /// 가장 긴 줄의 폭
    let width: CGFloat

    static let step = 40, longestLine = 2_000

    init(_ k: Key) {
        let s = k.setting, all = k.text.split(separator: "\n", omittingEmptySubsequences: false)
        let lines = k.most.map { all.prefix($0) } ?? all[...]
        let shown = lines.map { $0.utf8.count > Self.longestLine ? $0.prefix(Self.longestLine / 2) + "…" : $0 }
        let art = shown.contains { $0.unicodeScalars.contains { (0x2500...0x257F).contains($0.value) } } && k.text.hasHangul
        let marks = Dictionary(grouping: k.hits, by: \.place)
        var runs = Lexer.runs(shown.joined(separator: "\n"), language: k.language)[...], from = 0, list: [Chunk] = []
        for start in stride(from: 0, to: max(1, shown.count), by: Self.step) {
            let part = shown[start..<min(start + Self.step, shown.count)]
            var out = Weave(strands: [], isArt: art), at = 0
            for (i, line) in part.enumerated() {
                out.strands += Self.dress(line, from: from, runs: &runs, setting: s)
                if i + 1 < part.count { out.strands.append(Strand(text: "\n", face: s.mono, tone: .text)) }
                out.marks += (marks[start + i] ?? []).map { .init(range: at + $0.range.lowerBound..<at + $0.range.upperBound, isCurrent: $0 == k.current) }
                from += line.utf8.count + 1
                at += line.utf16.count + 1
            }
            list.append(Chunk(id: start, text: out))
        }
        chunks = list
        let longest = shown.max { $0.utf8.count < $1.utf8.count } ?? ""
        width = (Setting.width(String(longest), s.mono) * (art ? 1.3 : 1) + s.code * 2).rounded(.up)
    }

    private static func dress(_ line: Substring, from: Int, runs: inout ArraySlice<Lexer.Run>, setting s: Setting) -> [Strand] {
        var out: [Strand] = [], at = line.utf8.startIndex, i = from
        let end = from + line.utf8.count
        while i < end, let run = runs.first {
            let stop = min(run.range.upperBound, end), next = line.utf8.index(at, offsetBy: stop - i)
            let tone: Tone = switch run.kind {
            case .word, .added: .ink
            case .plain: .text
            case .text: .soft
            case .note, .removed: .faint
            }
            out.append(Strand(text: String(line[at..<next]), face: run.kind == .word ? s.mono.with(.semibold) : s.mono, tone: tone, strike: run.kind == .removed))
            (at, i) = (next, stop)
            if stop == run.range.upperBound { runs.removeFirst() } else { break }
        }
        // 줄바꿈까지 지난 조각은 버린다
        while let run = runs.first, run.range.upperBound <= end { runs.removeFirst() }
        return out
    }
}
