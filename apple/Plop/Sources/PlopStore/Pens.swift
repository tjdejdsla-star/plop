import Foundation
import Observation
import PlopData

/// 어디에 쓰는 말인가.
public nonisolated enum Target: Hashable, Sendable {
    /// 첫 화면. 어디로 갈지는 plop 이 정한다.
    case home
    case thread(Int)
    /// 새 스레드의 첫 말. 프로젝트를 정해 두었으면 그 이름.
    case new(project: String? = nil)
    case room(String)
    /// 그 일이나 결과에 대해서.
    case job(Int)
    case memo(Int)
}

/// 쓰는 칸들에 든 것. 화면이 사라져도 쓰던 것은 남고, 다른 화면이 글을 넣어 줄 수 있다.
///
///     plop.pens[.thread(12)].put("사진을 더 밝게 해 줘")   // 글을 넣고 커서를 둔다
///     plop.pens[.thread(12)].cite("초대장 문구")          // 인용해 답하기
///     go(.thread(12))
public final class Pens {
    private var pens: [Target: Pen] = [:]

    init() {}

    public subscript(target: Target) -> Pen {
        if let pen = pens[target] { return pen }
        let pen = Pen(target)
        pens[target] = pen
        return pen
    }
}

/// 쓰는 칸 하나에 든 것.
@Observable public final class Pen {
    public let target: Target
    public var text = ""
    /// 답하려는 말. 보낼 때 인용으로 앞에 붙는다.
    public var cited: String?
    /// 커서가 이 칸에 있나. 참으로 바꾸면 커서를 둔다.
    public var isTyping = false

    init(_ target: Target) { self.target = target }

    /// 글을 넣고 커서를 둔다. 쓰던 글이 있으면 그 뒤에 잇는다.
    public func put(_ words: String) {
        text = text.isEmpty ? words : "\(text)\n\(words)"
        isTyping = true
    }

    /// 이 말에 답한다.
    public func cite(_ words: String) {
        let line = words.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard !line.isEmpty else { return }
        cited = line.count > 90 ? line.prefix(88) + "…" : line
        isTyping = true
    }

    /// 보낼 한 줄로 만들고 칸을 비운다. 보낼 것이 없으면 nil.
    public func take() -> Line? {
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !said.isEmpty else { return nil }
        var line = Line(cited.map { "> \($0)\n\n\(said)" } ?? said)
        switch target {
        case .home: break
        case .thread(let id): line.thread = id
        case .new(let project): line.project = project
        case .room(let name): line.project = name
        case .job(let id): line.job = id
        case .memo(let id): line.refs = [.memo(id)]
        }
        text = ""
        cited = nil
        return line
    }
}
