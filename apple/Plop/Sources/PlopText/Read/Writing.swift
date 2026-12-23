import Foundation
import PlopData

/// 읽어 둔 글 한 편. 화면(`Page`, `Snippet`)은 이것을 받아 그리기만 한다.
///
///     let w = await Writing.read(markdown)      // 화면 밖에서 읽는다
///     let w = Writing(served: json)             // 본체가 덩이로 나눠 준 글(/done/:id/doc)
public nonisolated struct Writing: Sendable, Equatable {
    public var title: String?
    public let blocks: [Block]
    let parts: [Part]

    public init(title: String? = nil, blocks: [Block] = []) {
        self.init(title: title, blocks: blocks, parts: Part.group(blocks))
    }

    init(title: String?, blocks: [Block], parts: [Part]) {
        self.title = title
        self.blocks = blocks
        self.parts = parts
    }

    /// 짧은 글은 바로 읽어도 된다. 길면 `read` 로 화면 밖에서.
    public init(_ markdown: String) {
        var r = Reader()
        r.append(markdown)
        r.finish()
        self.init(title: nil, blocks: r.blocks, parts: r.parts)
    }

    public init(bytes: Data) {
        var r = Reader()
        r.append(bytes)
        r.finish()
        self.init(title: nil, blocks: r.blocks, parts: r.parts)
    }

    @concurrent public static func read(_ markdown: String) async -> Writing { Writing(markdown) }
    @concurrent public static func read(bytes: Data) async -> Writing { Writing(bytes: bytes) }

    public var isEmpty: Bool { blocks.isEmpty }

    /// 늘어나는 글은 마지막 덩이가 다르다. 거기부터 보면 앞을 다 견주지 않아도 된다.
    public static func == (a: Writing, b: Writing) -> Bool {
        a.title == b.title && a.blocks.count == b.blocks.count && a.blocks.last == b.blocks.last && a.blocks == b.blocks
    }

    /// 기호 없는 글. 통째로 복사하거나 나눌 때 쓴다. 표는 칸 사이가 탭이라 표 앱에 그대로 붙는다.
    public var plain: String {
        var out = "", last: Block?
        for block in blocks {
            let text = block.plain
            guard !text.isEmpty else { continue }
            if let last { out += last.isItem && block.isItem ? "\n" : "\n\n" }
            out += text
            last = block
        }
        return out
    }
}

nonisolated extension Block {
    var isItem: Bool { if case .item = body { true } else { false } }

    /// 덩이 하나의 기호 없는 글.
    public var plain: String {
        let pad = String(repeating: "  ", count: max(0, depth - 1))
        switch body {
        case .heading(let h): return h.text.plain
        case .paragraph(let t): return t.plain
        case .item(let mark, let t):
            let sign = switch mark {
            case .dot: "•"
            case .number(let n): "\(n)."
            case .check(let done): done ? "☑" : "☐"
            }
            return "\(pad)\(sign) \(t.plain)"
        case .callout(let c): return c.text.plain
        case .code(let c): return c.text
        case .table(let t): return t.plain
        case .picture(let p): return p.alt
        case .rule: return ""
        case .steps(let list): return Self.lines(list, pad: "").joined(separator: "\n")
        case .chart(let c): return c.spoken
        case .math(let s): return s
        }
    }

    private static func lines(_ steps: [Step], pad: String) -> [String] {
        steps.enumerated().flatMap { i, s in
            ["\(pad)\(i + 1). \(s.title.plain)" + (s.more.map { ": \($0.plain)" } ?? "")] + lines(s.branches, pad: pad + "   ")
        }
    }
}

nonisolated extension Block.Table {
    public var plain: String {
        ((head.map { [$0] } ?? []) + rows).map { row in
            row.map { $0.plain.replacing("\n", with: " ").replacing("\t", with: " ") }.joined(separator: "\t")
        }.joined(separator: "\n")
    }
}

/// 글을 조금씩 받아 읽는다. 뒤에 붙은 글이 바꿀 수 있는 것은 마지막 덩이뿐이라 거기부터만 다시 읽는다.
nonisolated struct Reader {
    private(set) var blocks: [Block] = []
    private(set) var parts: [Part] = []
    private var text: [UInt8] = []
    private var mark = Scan.State()

    mutating func append(_ more: String) {
        text.append(contentsOf: more.utf8)
        scan(growing: true)
    }

    mutating func append(_ more: Data) {
        text.append(contentsOf: more)
        scan(growing: true)
    }

    /// 글이 다 왔다. 끝까지 닫히지 않은 표시를 글로 볼지 버릴지 여기서 정한다.
    mutating func finish() {
        let end = scan(growing: false)
        // 뒤에서 나온 주소를 앞에서 쓴 이름에 이으려면 처음부터 읽어야 한다. 덩이의 번호는 그대로다
        guard end.missing, !end.refs.isEmpty else { return }
        mark = Scan.State(refs: end.refs)
        scan(growing: false)
    }

    var bytes: Int { text.count }

    @discardableResult
    private mutating func scan(growing: Bool) -> Scan.State {
        let keep = mark.count
        var list = blocks, end = mark
        blocks = []
        list.removeLast(list.count - keep)
        text.withUnsafeBufferPointer { b in
            var s = Scan(b, growing: growing, blocks: list, from: mark)
            list = []
            s.read()
            mark = s.mark
            end = s.state
            list = s.blocks
        }
        blocks = list
        parts = Part.group(blocks, keeping: parts, until: keep)
        return end
    }
}
