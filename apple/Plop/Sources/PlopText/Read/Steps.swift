/// ```flow 안에 적은 단계. "받기: 글을 읽어요 -> 나누기" 처럼 화살표나 줄로 잇고, 들여 쓴 "- " 는 앞 단계의 갈래다.
nonisolated extension Block.Step {
    /// 단계가 둘이 안 되고 갈래도 없으면 흐름이 아니다.
    static func read(_ text: String) -> [Block.Step]? {
        var steps: [Block.Step] = []
        for raw in text.split(whereSeparator: \.isNewline) {
            let line = raw.trimmed
            guard !line.isEmpty else { continue }
            let inside = raw.first == " " || raw.first == "\t"
            if let first = line.first, "-*+".contains(first), line.dropFirst().first == " ", !steps.isEmpty, inside || !line.contains(where: { $0 == "→" }) && !line.contains("->") {
                if let branch = one(line.dropFirst(2)) { steps[steps.count - 1].branches.append(branch) }
                continue
            }
            steps += arrows(line).compactMap(one)
        }
        guard steps.count >= 2 || steps.contains(where: { !$0.branches.isEmpty }) else { return nil }
        return Array(steps.prefix(40))
    }

    private static func arrows(_ line: Substring) -> [Substring] {
        var line = String(line)
        for sign in ["->", "=>", "▶"] { line = line.replacing(sign, with: "→") }
        return line.split(separator: "→").map { Substring($0) }
    }

    private static func one(_ raw: Substring) -> Block.Step? {
        var s = raw.trimmed
        let digits = s.prefix(while: \.isNumber)
        if !digits.isEmpty, digits.count <= 2 {
            let rest = s.dropFirst(digits.count)
            // ① 은 그 글자 하나로 번호다
            if digits.unicodeScalars.allSatisfy({ (0x2460...0x2473).contains($0.value) }) { s = rest.trimmed }
            else if let c = rest.first, ".)".contains(c), rest.dropFirst().first == " " { s = rest.dropFirst(2).trimmed }
        }
        guard !s.isEmpty else { return nil }
        var title = s, more = Substring()
        if let bar = s.firstIndex(of: "|") {
            (title, more) = (s[..<bar], s[s.index(after: bar)...])
        } else if let colon = s.firstIndex(where: { $0 == ":" || $0 == "：" }), s[..<colon].count <= 28,
                  s[s.index(after: colon)...].first == " ", !s[..<colon].hasPrefix("http") {
            (title, more) = (s[..<colon], s[s.index(after: colon)...])
        }
        let name = InlineReader.read(title.trimmed), extra = InlineReader.read(more.trimmed)
        guard !name.isEmpty else { return nil }
        return Block.Step(title: name, more: extra.isEmpty ? nil : extra)
    }
}

nonisolated extension InlineReader {
    static func read(_ s: some StringProtocol, growing: Bool = false) -> Inline {
        var s = String(s)
        return s.withUTF8 { read($0, growing: growing).text }
    }
}

nonisolated extension StringProtocol {
    var trimmed: SubSequence {
        var a = startIndex, z = endIndex
        while a < z, self[a].isWhitespace { a = index(after: a) }
        while a < z, self[index(before: z)].isWhitespace { z = index(before: z) }
        return self[a..<z]
    }
}
