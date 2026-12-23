import Foundation

/// 코드의 낱말을 몇 갈래로만 나눈다. 색이 아니라 굵기와 짙기로 보이므로 이만큼이면 충분하다.
nonisolated struct Lexer {
    enum Kind: UInt8, Sendable { case plain, word, text, note, added, removed }

    struct Run: Sendable, Equatable {
        var range: Range<Int>
        var kind: Kind
    }

    /// 언어마다 다른 것: 설명의 시작, 여러 줄 설명, 낱말표를 쓰는지.
    private struct Grammar {
        var line: [StaticString] = []
        var block: (StaticString, StaticString)?
        var words = true
        var quotes: [UInt8] = [UInt8(ascii: "\""), UInt8(ascii: "'")]
        var folded = false
    }

    private static func grammar(_ language: String?) -> Grammar? {
        let quote = UInt8(ascii: "\""), one = UInt8(ascii: "'"), tick = Sign.tick
        switch language?.lowercased() ?? "" {
        case "swift", "rust", "rs", "c", "cpp", "c++", "h", "objc", "cs", "csharp", "java", "kotlin", "kt", "go", "dart", "scala", "php", "zig":
            return Grammar(line: ["//"], block: ("/*", "*/"))
        case "js", "javascript", "jsx", "ts", "typescript", "tsx", "mjs", "vue", "svelte": return Grammar(line: ["//"], block: ("/*", "*/"), quotes: [quote, one, tick])
        case "css", "scss", "less": return Grammar(line: [], block: ("/*", "*/"), words: false)
        case "py", "python", "rb", "ruby", "sh", "bash", "zsh", "shell", "console", "fish", "perl", "r", "elixir", "dockerfile", "makefile", "make", "nix":
            return Grammar(line: ["#"])
        case "yaml", "yml", "toml", "ini", "conf", "env": return Grammar(line: ["#"], words: false)
        case "sql", "lua", "haskell", "hs": return Grammar(line: ["--"], block: ("/*", "*/"), folded: true)
        case "html", "xml", "svg": return Grammar(line: [], block: ("<!--", "-->"), words: false)
        case "json", "jsonc", "json5": return Grammar(line: ["//"], words: false)
        case "diff", "patch": return Grammar(words: false, quotes: [])
        default: return nil
        }
    }

    private static let words: Set<String> = Set("""
        abstract actor and as assert async await begin bool boolean break by case catch char class const continue create def default defer del delete do done double drop elif else end enum
        esac except export extends extension false fi final finally float fn for foreach from func function global group guard having if impl implements import in init insert instanceof int
        interface into is join lambda let limit local long loop match mod mut namespace new nil none not null of on operator or order override package pass private protected protocol pub public
        raise return select self set short static string struct super switch table then this throw throws trait true try type typealias typeof union unless update use using val values var void
        when where while with yield None True False String Int Bool Self
        """.split(whereSeparator: \.isWhitespace).map(String.init))

    /// 빈틈없이 이어지는 조각들. 모르는 언어면 통째로 하나.
    static func runs(_ text: String, language: String?) -> [Run] {
        var text = text
        guard let g = grammar(language) else { return [Run(range: 0..<text.utf8.count, kind: .plain)] }
        let isDiff = ["diff", "patch"].contains(language?.lowercased())
        return text.withUTF8 { isDiff ? changes($0) : Lexer(b: $0, g: g).read() }
    }

    private let b: Bytes
    private let g: Grammar

    private func read() -> [Run] {
        var out: [Run] = [], i = 0, start = 0
        func put(_ kind: Kind, _ r: Range<Int>) {
            if start < r.lowerBound { out.append(Run(range: start..<r.lowerBound, kind: .plain)) }
            out.append(Run(range: r, kind: kind))
            start = r.upperBound
        }
        while i < b.count {
            let c = b[i]
            if let (open, close) = g.block, b.has(open, at: i) {
                var k = i + open.utf8CodeUnitCount
                while k < b.count, !b.has(close, at: k) { k += 1 }
                k = min(k + close.utf8CodeUnitCount, b.count)
                put(.note, i..<k)
                i = k
            } else if g.line.contains(where: { b.has($0, at: i) }), i == 0 || b[i - 1].isBlank || b[i - 1] == Sign.newline || !b[i - 1].isWord && b[i - 1] != Sign.colon && b[i - 1] != Sign.dollar {
                let end = b.lineEnd(i)
                put(.note, i..<end)
                i = end
            } else if g.quotes.contains(c), let end = quoted(from: i) {
                put(.text, i..<end)
                i = end
            } else if c.isLetter || c == Sign.under {
                var k = i
                while k < b.count, b[k].isWord || b[k] == Sign.under { k += 1 }
                if g.words, k - i <= 12, i == 0 || b[i - 1] != Sign.dot && b[i - 1] != Sign.dash {
                    let word = b.text(i..<k)
                    if Self.words.contains(word) || (g.folded && Self.words.contains(word.lowercased())) { put(.word, i..<k) }
                }
                i = k
            } else {
                i += 1
            }
        }
        if start < b.count { out.append(Run(range: start..<b.count, kind: .plain)) }
        return out
    }

    /// 따옴표를 닫는 자리의 뒤. 같은 줄에서 닫히지 않으면 따옴표가 아니다(세 겹과 ` 는 줄을 넘는다).
    private func quoted(from i: Int) -> Int? {
        let q = b[i]
        if b.run(at: i, to: min(b.count, i + 3)) == 3 {
            var k = i + 3
            while k + 2 < b.count, !(b[k] == q && b[k + 1] == q && b[k + 2] == q) { k += 1 }
            return min(k + 3, b.count)
        }
        var k = i + 1
        while k < b.count {
            if b[k] == Sign.back { k += 2; continue }
            if b[k] == q { return k + 1 }
            if b[k] == Sign.newline, q != Sign.tick { return nil }
            k += 1
        }
        return nil
    }

    private static func changes(_ b: Bytes) -> [Run] {
        var out: [Run] = [], i = 0
        while i < b.count {
            let end = min(b.lineEnd(i) + 1, b.count)
            let kind: Kind = b.has("+++", at: i) || b.has("---", at: i) || b.has("@@", at: i) || b.has("diff ", at: i) || b.has("index ", at: i) ? .note : b[i] == Sign.plus ? .added : b[i] == Sign.dash ? .removed : .plain
            if let last = out.last, last.kind == kind { out[out.count - 1].range = last.range.lowerBound..<end } else { out.append(Run(range: i..<end, kind: kind)) }
            i = end
        }
        return out
    }
}
