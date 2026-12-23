import Foundation

/// AI 가 쓴 글에서 사람이 볼 것만 남긴다: 파일 길, 명령어, 마크다운 기호, 일 번호를 걷는다.
public enum Plain {
    /// 한 줄로. 보일 것이 없으면 nil.
    public static func line(_ text: String) -> String? {
        if isClean(text[...]) { return text }
        var rest = text[...]
        while !rest.isEmpty {
            let end = rest.utf8.firstIndex { $0 == 0x0A || $0 == 0x0D } ?? rest.endIndex
            if let line = clean(rest[..<end]) { return line }
            rest = end < rest.endIndex ? rest[rest.utf8.index(after: end)...] : ""
        }
        return nil
    }

    /// 여러 줄 그대로. 명령어만 든 줄과 기록 머리는 빠진다.
    public static func text(_ text: String) -> String? {
        if isClean(text[...]) { return text }
        var out: [String] = []
        for raw in text.split(omittingEmptySubsequences: false, whereSeparator: \.isNewline) {
            if let line = clean(raw) {
                out.append(line)
            } else if raw.allSatisfy(\.isWhitespace), let last = out.last, !last.isEmpty {
                out.append("")
            }
        }
        while out.last?.isEmpty == true { out.removeLast() }
        return out.isEmpty ? nil : out.joined(separator: "\n")
    }

    private static func clean(_ raw: Substring) -> String? {
        if isClean(raw) { return String(raw) }
        let bare = unmark(raw)
        guard !bare.isEmpty, !isRecord(bare), !isCommand(bare) else { return nil }
        let words = bare.split(separator: " ")
        let line = has(bare, "/\\") ? words.map(word).joined(separator: " ") : words.joined(separator: " ")
        let said = numbers(line)
        return said.contains { $0.isLetter || $0.isNumber } ? said : nil
    }

    /// 걷을 것이 없는 한 줄인가. 화면에 오는 글은 거의 다 이렇다. 바이트만 한 번 훑으니, 글자마다 뜯어보는
    /// 아래 길보다 수십 배 빠르다. 조금이라도 의심스러우면 false.
    private static func isClean(_ text: Substring) -> Bool {
        var text = text
        return text.withUTF8 { bytes in
            guard let first = bytes.first, let last = bytes.last, first > 0x20, last > 0x20, !odd.contains(first) else { return false }
            var (hasWord, hasHangul, before) = (false, false, UInt8(0))
            for b in bytes {
                if b >= 0x80 {
                    if b >= 0xEA, b <= 0xED { hasHangul = true }
                } else {
                    if b < 0x20 || (b == 0x20 && before == 0x20) || marks.contains(b) { return false }
                    if b >= 0x30, b <= 0x39 || (b | 0x20 >= 0x61 && b | 0x20 <= 0x7A) { hasWord = true }
                }
                before = b
            }
            // 우리말이 없고 작은 글자로 시작하면 명령어일 수 있다
            guard hasHangul || (hasWord && !(first >= 0x61 && first <= 0x7A)) else { return false }
            return bytes.count < 3 || !headStarts.contains([bytes[0], bytes[1], bytes[2]])
        }
    }

    /// 바이트 몇 가지를 비트로 적어 둔 것.
    private struct Bytes {
        var low: UInt64 = 0
        var high: UInt64 = 0
        init(_ text: String) {
            for b in text.utf8 where b < 0x80 { if b < 64 { low |= 1 << UInt64(b) } else { high |= 1 << UInt64(b - 64) } }
        }
        @inline(__always) func contains(_ b: UInt8) -> Bool {
            b < 64 ? low >> UInt64(b) & 1 == 1 : b < 128 && high >> UInt64(b - 64) & 1 == 1
        }
    }
    private static let marks = Bytes("#*/[\\_`")
    /// 줄 맨 앞에 있을 때만 뜻이 있는 것.
    private static let odd = Bytes("->$%")
    private static let headStarts = heads.map { Array($0.utf8.prefix(3)) }

    private static func has(_ text: some StringProtocol, _ any: String) -> Bool {
        let any = Bytes(any)
        return text.utf8.contains { any.contains($0) }
    }

    // MARK: 기호

    /// 줄 앞의 #, -, > 와 글 속의 **, `, [글](주소) 를 걷는다.
    private static func unmark(_ raw: Substring) -> String {
        var s = raw.drop { $0.isWhitespace || $0 == ">" }
        // "# 제목" 의 # 만. "#7" 은 번호다
        let title = s.drop { $0 == "#" }
        if title.first?.isWhitespace != false { s = title.drop(while: \.isWhitespace) }
        while let first = s.first, "-*•".contains(first), s.dropFirst().first == " " { s = s.dropFirst(2) }
        for box in ["[ ] ", "[x] ", "[X] "] where s.hasPrefix(box) { s = s.dropFirst(4) }
        guard has(s, "`*_[") else { return s.trimmingCharacters(in: .whitespaces) }
        var out = ""
        out.reserveCapacity(s.utf8.count)
        while let c = s.first {
            switch c {
            case "`":
                s = s.dropFirst()
            case "*", "_":
                let same = s.prefix { $0 == c }
                if same.count == 1 { out.append(c) }
                s = s.dropFirst(same.count)
            case "!" where s.dropFirst().first == "[":
                if let picture = link(s.dropFirst()) { s = picture.rest } else { s = s.dropFirst() }
            case "[":
                if let l = link(s) {
                    out += l.name
                    s = l.rest
                } else {
                    out.append(c)
                    s = s.dropFirst()
                }
            default:
                out.append(c)
                s = s.dropFirst()
            }
        }
        return out.trimmingCharacters(in: .whitespaces)
    }

    private static func link(_ s: Substring) -> (name: Substring, rest: Substring)? {
        guard let end = s.firstIndex(of: "]"), s[s.index(after: end)...].first == "(" else { return nil }
        let after = s[s.index(after: end)...]
        guard let close = after.firstIndex(of: ")") else { return nil }
        return (s[s.index(after: s.startIndex)..<end], after[after.index(after: close)...])
    }

    // MARK: 길

    /// 길이면 마지막 이름만 남긴다. 문장 한가운데의 길을 통째로 빼면 말이 이어지지 않는다.
    private static func word(_ w: Substring) -> String {
        let open = w.prefix { "(\"'‘“「『".contains($0) }
        var body = w.dropFirst(open.count)
        let ends = body.reversed().prefix { ".,!?)\"'’”」』:;".contains($0) }.count
        let close = body.suffix(ends)
        body = body.dropLast(ends)
        guard isPath(body) else { return String(w) }
        let name = body.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init) ?? ""
        return "\(open)\(name.removingPercentEncoding ?? name)\(close)"
    }

    private static func isPath(_ w: Substring) -> Bool {
        if w.contains("://") { return w.hasPrefix("file://") }
        if ["/", "~/", "./", "../"].contains(where: w.hasPrefix) { return w.dropFirst().contains { $0.isLetter || $0.isNumber } && w.count > 2 }
        if w.dropFirst().hasPrefix(":\\") { return true }
        let parts = w.split(separator: "/", omittingEmptySubsequences: false)
        guard parts.count > 1, let last = parts.last else { return false }
        // "낮/밤" 같은 말은 두고 "src/main.rs", "작업실/drafts/글.md" 만
        return parts.count > 3 || hasExtension(last)
    }

    private static func hasExtension(_ name: Substring) -> Bool {
        guard let dot = name.lastIndex(of: "."), dot > name.startIndex else { return false }
        let ext = name[name.index(after: dot)...]
        return (1...5).contains(ext.count) && ext.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber) } && ext.contains(where: \.isLetter)
    }

    // MARK: 명령과 기록

    private static let programs: Set<Substring> = [
        "cd", "git", "gh", "npm", "npx", "node", "python", "python3", "pip", "pip3", "bash", "sh", "zsh", "curl", "ssh", "scp", "rsync",
        "cargo", "swift", "xcodebuild", "xcrun", "brew", "docker", "make", "sudo", "chmod", "mkdir", "rm", "cp", "mv", "ls", "cat", "grep", "sed",
        "launchctl", "osascript", "open", "echo", "export", "tail", "head", "kill", "defaults", "sqlite3", "ffmpeg", "uv", "bun", "yarn", "pnpm",
    ]

    /// 앞머리가 프로그램 이름이고 우리말이 섞이지 않은 줄.
    private static func isCommand(_ s: String) -> Bool {
        if s.hasPrefix("$ ") || s.hasPrefix("% ") { return true }
        guard let first = s.split(separator: " ", maxSplits: 1).first, programs.contains(first) else { return false }
        return !s.unicodeScalars.contains { (0xAC00...0xD7A3).contains($0.value) }
    }

    private static let heads = ["자동 허용", "기억한 허락", "검토 AI", "되돌리는 법", "되돌리기:", "[첨부]", "요청 접수"]

    private static func isRecord(_ s: String) -> Bool {
        heads.contains(where: s.hasPrefix)
    }

    // MARK: 일 번호

    /// "일 #12 를" → "그 일을". "#12" 만 있으면 뺀다. "PR #12" 의 번호는 GitHub 에서 쓰는 이름이라 둔다.
    private static func numbers(_ s: String) -> String {
        guard s.contains("#") else { return s }
        var out: [Substring] = []
        var words = s.split(separator: " ")[...]
        while let w = words.popFirst() {
            let digits = w.dropFirst().prefix(while: \.isNumber)
            guard w.first == "#", !digits.isEmpty, !(out.last.map(outside.contains) ?? false) else {
                out.append(w)
                continue
            }
            var after = w.dropFirst(1 + digits.count)
            guard out.last == "일" else {
                if !after.isEmpty, !after.allSatisfy(\.isLetter) { out.append(after) }
                continue
            }
            out.removeLast()
            if after.isEmpty, let next = words.first, particles[next] != nil { after = words.removeFirst() }
            out.append(contentsOf: ["그", "일\(particles[after] ?? String(after))"])
        }
        return out.joined(separator: " ")
    }

    private static let outside: Set<Substring> = ["PR", "이슈", "issue", "Issue"]
    private static let particles: [Substring: String] = [
        "를": "을", "을": "을", "는": "은", "은": "은", "가": "이", "이": "이", "와": "과", "과": "과", "로": "로", "으로": "로", "에": "에", "의": "의",
    ]
}
