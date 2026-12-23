/// 그림으로 그릴 흐름. 글로 적은 그림(mermaid)을 읽어 만든다.
public nonisolated enum Chart: Sendable, Hashable {
    case flow(Flow)
    case talk(Talk)

    /// 상자와 화살표.
    public struct Flow: Sendable, Hashable {
        public enum Shape: Sendable, Hashable { case box, round, diamond, circle, store }
        public enum Stroke: Sendable, Hashable { case plain, dotted, thick, hidden }

        public struct Node: Sendable, Hashable {
            public var text: String
            public var shape: Shape
            public var group: Int?
        }

        public struct Edge: Sendable, Hashable {
            public var from: Int
            public var to: Int
            public var label: String?
            public var stroke: Stroke
            public var arrow: Bool
        }

        /// 옆으로 흐르는가(LR)
        public var across: Bool
        public var nodes: [Node]
        public var edges: [Edge]
        public var groups: [String]
    }

    /// 여럿이 주고받는 차례.
    public struct Talk: Sendable, Hashable {
        public enum Step: Sendable, Hashable {
            case say(from: Int, to: Int, text: String, dashed: Bool)
            case note(over: [Int], text: String)
            /// 묶음의 시작("되풀이", "아니면")
            case part(String)
        }

        public var people: [String]
        public var steps: [Step]
    }

    /// 알아보지 못하는 것이 하나라도 있으면 nil. 반쯤 맞는 그림보다 적힌 글이 낫다.
    public static func read(_ text: String) -> Chart? {
        guard text.utf8.count < 20_000 else { return nil }
        let lines = text.split(whereSeparator: { $0.isNewline || $0 == ";" }).map(\.trimmed).filter { !$0.isEmpty && !$0.hasPrefix("%%") }
        guard let head = lines.first(where: { !$0.hasPrefix("---") && !$0.hasPrefix("title:") && !$0.hasPrefix("config:") }), let at = lines.firstIndex(of: head) else { return nil }
        let kind = head.prefix { !$0.isWhitespace }
        let rest = lines[(at + 1)...]
        switch kind {
        case "graph", "flowchart", "flowchart-elk":
            var r = FlowReader(across: ["LR", "RL"].contains(head.dropFirst(kind.count).trimmed.prefix(2)))
            return r.read(rest).map(Chart.flow)
        case "stateDiagram", "stateDiagram-v2":
            var r = FlowReader(across: false, states: true)
            return r.read(rest).map(Chart.flow)
        case "sequenceDiagram": return TalkReader.read(rest).map(Chart.talk)
        default: return nil
        }
    }

    /// 화면 읽기가 들려줄 글이자, 글로 복사할 때의 글.
    public var spoken: String {
        switch self {
        case .flow(let f):
            let lines = f.edges.filter { $0.stroke != .hidden }.map { e in
                "\(f.nodes[e.from].text) → \(f.nodes[e.to].text)\(e.label.map { " (\($0))" } ?? "")"
            }
            return (lines.isEmpty ? f.nodes.map(\.text) : lines).joined(separator: "\n").replacing("\n\n", with: "\n")
        case .talk(let t):
            return t.steps.map { step in
                switch step {
                case .say(let from, let to, let text, _): "\(t.people[from]) → \(t.people[to]): \(text)"
                case .note(_, let text): text
                case .part(let name): name
                }
            }.joined(separator: "\n")
        }
    }

    static func words(_ raw: some StringProtocol) -> String {
        var s = String(raw).trimmed
        if s.count >= 2, s.first == "\"", s.last == "\"" { s = s.dropFirst().dropLast() }
        if s.count >= 2, s.first == "`", s.last == "`" { s = s.dropFirst().dropLast() }
        let text = String(s).replacing("\\n", with: "\n").replacing("#quot;", with: "\"")
        return InlineReader.read(text).plain.split(separator: "\n").map { String($0.trimmed) }.joined(separator: "\n")
    }
}
