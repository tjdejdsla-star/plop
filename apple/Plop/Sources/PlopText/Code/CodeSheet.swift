import SwiftUI

/// 그릴 준비가 된 코드. 마흔 줄씩 나누어 보이는 것만 앉힐 수 있게 한다.
nonisolated struct CodeSheet: Sendable {
    struct Chunk: Sendable, Identifiable {
        let id: Int
        let text: AttributedString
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
        let text = shown.joined(separator: "\n")
        var runs = Lexer.runs(text, language: k.language)[...], from = 0, list: [Chunk] = []
        for start in stride(from: 0, to: max(1, shown.count), by: Self.step) {
            let part = shown[start..<min(start + Self.step, shown.count)]
            var out = AttributedString()
            for (i, line) in part.enumerated() {
                let end = from + line.utf8.count
                var row = Self.dress(line, from: from, runs: &runs, setting: s, art: art).marked(marks[start + i] ?? [], current: k.current, look: s.look)
                if i + 1 < part.count { row += AttributedString("\n") }
                out += row
                from = end + 1
            }
            list.append(Chunk(id: start, text: out))
        }
        chunks = list
        let longest = shown.max { $0.utf8.count < $1.utf8.count } ?? ""
        width = Setting.width(String(longest), s.mono) + s.code
    }

    private static func dress(_ line: Substring, from: Int, runs: inout ArraySlice<Lexer.Run>, setting s: Setting, art: Bool) -> AttributedString {
        var out = AttributedString(), at = line.utf8.startIndex, i = from
        let end = from + line.utf8.count
        while i < end, let run = runs.first {
            let stop = min(run.range.upperBound, end), next = line.utf8.index(at, offsetBy: stop - i)
            var part = AttributedString(line[at..<next])
            let face = run.kind == .word ? s.mono.with(.semibold) : s.mono
            part.font = face.font
            part.foregroundColor = switch run.kind {
            case .word, .added: s.look.ink
            case .plain: s.look.text
            case .text: s.look.soft
            case .note, .removed: s.look.faint
            }
            if run.kind == .removed { part.strikethroughStyle = Text.LineStyle(pattern: .solid, color: s.look.faint) }
            if art { part = part.squared(face) }
            out += part
            (at, i) = (next, stop)
            if stop == run.range.upperBound { runs.removeFirst() } else { break }
        }
        // 줄바꿈까지 지난 조각은 버린다
        while let run = runs.first, run.range.upperBound <= end { runs.removeFirst() }
        return out
    }
}

nonisolated extension AttributedString {
    /// 글자로 그린 상자가 어긋나지 않게 한글을 영어 두 글자 폭에 맞춘다.
    fileprivate func squared(_ face: Face) -> AttributedString {
        let cell = Setting.width("0", face), wide = Setting.width("가", face)
        guard wide > 0, cell > 0 else { return self }
        var out = self
        for i in characters.indices where characters[i].unicodeScalars.first?.isWide == true {
            out[i..<characters.index(after: i)].kern = cell * 2 - wide
        }
        return out
    }
}
