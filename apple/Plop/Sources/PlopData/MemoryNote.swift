import Foundation

/// 답의 끝에 붙어 온 기억 한 줄. 글에서 떼어, 잊거나 허락하는 단추와 함께 따로 보인다.
public struct MemoryNote: Sendable, Hashable {
    public var text: String
    /// 적기 전에 물어본 것.
    public var isAsking: Bool
    /// 사람이 아니라 이 프로젝트의 기억에 적은 것이면 그 이름.
    public var project: String?

    public init(_ text: String, isAsking: Bool = false, project: String? = nil) {
        (self.text, self.isAsking, self.project) = (text, isAsking, project)
    }

    /// 답과 그 끝의 기억 줄을 가른다. 기억 줄만 온 답이면 글이 비어 있다.
    public static func split(_ answer: String) -> (words: String, notes: [MemoryNote]) {
        guard answer.contains("기억해 둘") || answer.contains(inProject) else { return (answer, []) }
        var lines = answer.split(separator: "\n", omittingEmptySubsequences: false)
        var notes: [MemoryNote] = [], isCut = false
        while let last = lines.last {
            let row = last.trimmingCharacters(in: .whitespaces)
            if row.isEmpty || isHint(row) {
                lines.removeLast()
            } else if let note = Self(row: row) {
                // 콜론 뒤가 아직 오지 않은 줄은 다 올 때까지 보이지 않는다
                if !note.text.isEmpty { notes.insert(note, at: 0) }
                lines.removeLast()
                isCut = true
            } else {
                break
            }
        }
        return isCut ? (lines.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines), notes) : (answer, [])
    }

    private static let inProject = "기억에 적어 둘게요:"

    /// (아니면 "방금 거 잊어 줘") 처럼 말로 하는 법을 적은 줄. 단추가 대신한다.
    private static func isHint(_ row: String) -> Bool {
        row.hasPrefix("(") && row.hasSuffix(")") && (row.contains("잊어 줘") || row.contains("기억해 줘"))
    }

    private init?(row: String) {
        for (head, isAsking) in [("기억해 둘게요:", false), ("기억해 둘까요:", true)] where row.hasPrefix(head) {
            self.init(row.dropFirst(head.count).trimmingCharacters(in: .whitespaces), isAsking: isAsking)
            return
        }
        guard let mark = row.firstRange(of: Self.inProject) else { return nil }
        let name = row[..<mark.lowerBound].trimmingCharacters(in: .whitespaces)
        guard name.count > 2, let first = name.first, let last = name.last, "'‘\"“".contains(first), "'’\"”".contains(last) else { return nil }
        self.init(row[mark.upperBound...].trimmingCharacters(in: .whitespaces), project: String(name.dropFirst().dropLast()))
    }
}

public extension Talk {
    /// 답과 그 끝의 기억 줄. 내 말은 적은 그대로다.
    var told: (words: String, notes: [MemoryNote]) { kind == .me ? (text, []) : MemoryNote.split(text) }
}
