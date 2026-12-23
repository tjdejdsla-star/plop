import Foundation

/// `git diff` 가 준 글을 줄마다 읽는다.
nonisolated struct PatchReader {
    private let b: Bytes
    private var files: [Patch.File] = []
    private var file: Patch.File?
    private var hunk: Patch.Hunk?
    private var old = 0, new = 0
    /// 이 뭉치에 남은 줄 수. 줄 앞의 - 가 뺀 줄인지 다음 파일의 시작(---)인지 가른다.
    private var leftOld = 0, leftNew = 0

    init(_ b: Bytes) { self.b = b }

    mutating func read() -> [Patch.File] {
        var i = 0
        while i < b.count {
            let stop = b.lineEnd(i)
            take(i..<(stop > i && b[stop - 1] == 0x0D ? stop - 1 : stop))
            i = stop + 1
        }
        endFile()
        return files
    }

    private mutating func take(_ r: Range<Int>) {
        if leftOld > 0 || leftNew > 0 {
            switch r.isEmpty ? Sign.space : b[r.lowerBound] {
            case Sign.space: return put(.same, r)
            case Sign.plus: return put(.added, r)
            case Sign.dash: return put(.removed, r)
            case Sign.back: return
            default: (leftOld, leftNew) = (0, 0)
            }
        }
        if b.has("diff --git ", at: r.lowerBound) { return begin(b.text(r)) }
        if b.has("@@ ", at: r.lowerBound) { return open(b.text(r)) }
        if b.has("--- ", at: r.lowerBound) {
            endHunk()
            if file == nil || file?.hunks.isEmpty == false { endFile(); file = Patch.File(id: files.count, path: "") }
            let path = Self.path(b.text(r.lowerBound + 4..<r.upperBound))
            if path == nil { file?.change = .added } else if file?.path.isEmpty == true { file?.path = path ?? "" }
        } else if b.has("+++ ", at: r.lowerBound) {
            if let path = Self.path(b.text(r.lowerBound + 4..<r.upperBound)) { file?.path = path } else { file?.change = .removed }
        } else if file != nil {
            detail(r)
        }
    }

    private mutating func detail(_ r: Range<Int>) {
        if b.has("new file", at: r.lowerBound) { file?.change = .added }
        else if b.has("deleted file", at: r.lowerBound) { file?.change = .removed }
        else if b.has("rename from ", at: r.lowerBound) { file?.old = Self.unquoted(b.text(r.lowerBound + 12..<r.upperBound)); file?.change = .renamed }
        else if b.has("rename to ", at: r.lowerBound) { file?.path = Self.unquoted(b.text(r.lowerBound + 10..<r.upperBound)) }
        else if b.has("Binary files", at: r.lowerBound) || b.has("GIT binary patch", at: r.lowerBound) {
            let path = file?.path ?? ""
            file?.kind = Patch.File.looksLikePicture(path) ? .picture : .binary
        }
    }

    private mutating func begin(_ line: String) {
        endFile()
        file = Patch.File(id: files.count, path: Self.target(line.dropFirst(11)))
    }

    private mutating func open(_ line: String) {
        endHunk()
        if file == nil { file = Patch.File(id: files.count, path: "") }
        let parts = line.split(separator: " ", maxSplits: 4, omittingEmptySubsequences: false)
        guard parts.count >= 4, let a = Self.span(parts[1]), let z = Self.span(parts[2]) else { return }
        let head = parts.count > 4 ? String(parts[4].trimmed) : ""
        hunk = Patch.Hunk(old: a.0, new: z.0, heading: head.isEmpty ? nil : head)
        (old, new, leftOld, leftNew) = (a.0, z.0, a.1, z.1)
    }

    private static func span(_ s: Substring) -> (Int, Int)? {
        let n = s.dropFirst().split(separator: ",").compactMap { Int($0) }
        return n.isEmpty ? nil : (n[0], n.count > 1 ? n[1] : 1)
    }

    private mutating func put(_ kind: Patch.Line.Kind, _ r: Range<Int>) {
        let text = r.isEmpty ? "" : b.text(r.lowerBound + 1..<r.upperBound)
        hunk?.lines.append(.init(kind: kind, text: text, old: kind == .added ? nil : old, new: kind == .removed ? nil : new))
        if kind != .added { old += 1; leftOld -= 1 }
        if kind != .removed { new += 1; leftNew -= 1 }
        if kind == .added { file?.added += 1 } else if kind == .removed { file?.removed += 1 }
    }

    private mutating func endHunk() {
        guard var h = hunk else { return }
        WordMarks.mark(&h.lines)
        file?.hunks.append(h)
        hunk = nil
        (leftOld, leftNew) = (0, 0)
    }

    private mutating func endFile() {
        endHunk()
        if let f = file { files.append(f) }
        file = nil
    }

    // MARK: 파일 이름

    /// "a/글.txt b/글.txt". 두 이름이 같으면 가운데서 나뉜다.
    private static func target(_ s: Substring) -> String {
        if s.hasPrefix("\"") || s.hasSuffix("\"") {
            let last = s.range(of: " \"", options: .backwards).map { s[s.index(after: $0.lowerBound)...] } ?? s
            return String(unquoted(String(last)).dropFirst(2))
        }
        let half = s.utf8.count / 2, mid = s.utf8.index(s.startIndex, offsetBy: half)
        if s.utf8[mid] == Sign.space { return String(s[s.utf8.index(after: mid)...].dropFirst(2)) }
        return s.range(of: " b/", options: .backwards).map { String(s[$0.upperBound...]) } ?? String(s)
    }

    /// --- 와 +++ 뒤의 이름. /dev/null 이면 nil.
    private static func path(_ raw: String) -> String? {
        let name = unquoted(raw.split(separator: "\t").first.map(String.init) ?? raw)
        guard name != "/dev/null" else { return nil }
        return name.hasPrefix("a/") || name.hasPrefix("b/") ? String(name.dropFirst(2)) : name
    }

    /// git 은 한글 이름을 "\355\225\234" 처럼 적는다.
    private static func unquoted(_ s: String) -> String {
        guard s.hasPrefix("\""), s.hasSuffix("\""), s.count >= 2 else { return s }
        var out: [UInt8] = [], bytes = Array(s.utf8.dropFirst().dropLast())[...]
        while let c = bytes.popFirst() {
            guard c == Sign.back, let next = bytes.first else { out.append(c); continue }
            if next.isDigit, bytes.count >= 3 {
                out.append(bytes.prefix(3).reduce(0) { ($0 &* 8) &+ ($1 &- 0x30) })
                bytes = bytes.dropFirst(3)
            } else {
                bytes = bytes.dropFirst()
                out.append(next == UInt8(ascii: "n") ? Sign.newline : next == UInt8(ascii: "t") ? Sign.tab : next)
            }
        }
        return String(decoding: out, as: UTF8.self)
    }
}

/// 뺀 줄과 더한 줄을 짝지어 달라진 낱말만 가려낸다.
nonisolated enum WordMarks {
    private static let longest = 600, most = 160

    static func mark(_ lines: inout [Patch.Line]) {
        var i = 0
        while i < lines.count {
            guard lines[i].kind == .removed else { i += 1; continue }
            var mid = i
            while mid < lines.count, lines[mid].kind == .removed { mid += 1 }
            var end = mid
            while end < lines.count, lines[end].kind == .added { end += 1 }
            // 줄 수가 많이 다르면 고친 것이 아니라 새로 쓴 것이다
            if end > mid, max(mid - i, end - mid) <= 3 * min(mid - i, end - mid) {
                for k in 0..<min(mid - i, end - mid) {
                    let (a, z) = compare(lines[i + k].text, lines[mid + k].text)
                    lines[i + k].words = a
                    lines[mid + k].words = z
                }
            }
            i = max(end, i + 1)
        }
    }

    /// 닮은 두 줄에서 서로 다른 자리. 거의 다 다르면 비운다(줄 전체가 바뀐 것으로 보이는 편이 낫다).
    static func compare(_ a: String, _ b: String) -> ([Range<Int>], [Range<Int>]) {
        guard a.utf8.count <= longest, b.utf8.count <= longest, a != b else { return ([], []) }
        let x = tokens(a), y = tokens(b)
        guard !x.isEmpty, !y.isEmpty, x.count <= most, y.count <= most else { return ([], []) }
        var table = [Int](repeating: 0, count: (x.count + 1) * (y.count + 1))
        let w = y.count + 1
        for i in stride(from: x.count - 1, through: 0, by: -1) {
            for j in stride(from: y.count - 1, through: 0, by: -1) {
                table[i * w + j] = x[i].text == y[j].text ? table[(i + 1) * w + j + 1] + x[i].text.utf8.count : max(table[(i + 1) * w + j], table[i * w + j + 1])
            }
        }
        guard Double(table[0]) >= Double(max(a.utf8.count, b.utf8.count)) * 0.35 else { return ([], []) }
        var i = 0, j = 0, left: [Range<Int>] = [], right: [Range<Int>] = []
        while i < x.count || j < y.count {
            if i < x.count, j < y.count, x[i].text == y[j].text { i += 1; j += 1 }
            else if j == y.count || (i < x.count && table[(i + 1) * w + j] >= table[i * w + j + 1]) { join(&left, x[i].range); i += 1 }
            else { join(&right, y[j].range); j += 1 }
        }
        return (left, right)
    }

    private static func join(_ list: inout [Range<Int>], _ r: Range<Int>) {
        if let last = list.last, last.upperBound == r.lowerBound { list[list.count - 1] = last.lowerBound..<r.upperBound } else { list.append(r) }
    }

    /// 낱말, 빈칸 묶음, 기호 하나씩.
    private static func tokens(_ s: String) -> [(text: Substring, range: Range<Int>)] {
        var out: [(text: Substring, range: Range<Int>)] = [], from = s.startIndex, at = 0
        let kind = { (u: Unicode.Scalar) in u.isWordPart || u == "_" ? 1 : u.isGap ? 2 : 0 }
        while from < s.endIndex {
            let k = kind(s.unicodeScalars[from])
            var to = s.index(after: from)
            while k != 0, to < s.endIndex, kind(s.unicodeScalars[to]) == k { to = s.index(after: to) }
            let n = s[from..<to].utf8.count
            out.append((s[from..<to], at..<at + n))
            (from, at) = (to, at + n)
        }
        return out
    }
}
