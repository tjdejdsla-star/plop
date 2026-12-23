/// mermaid 의 flowchart 와 stateDiagram 가운데 자주 쓰는 것: 상자 모양, 화살표 종류와 이름표, 한 줄에 이어 쓰기, 묶음.
nonisolated struct FlowReader {
    private var flow: Chart.Flow
    private var names: [String: Int] = [:]
    private var groups: [Int] = []
    private let states: Bool

    init(across: Bool, states: Bool = false) {
        flow = Chart.Flow(across: across, nodes: [], edges: [], groups: [])
        self.states = states
    }

    /// 그림에 뜻을 더하지 않는 줄
    private static let quiet: Set<String> = ["classDef", "class", "style", "linkStyle", "click", "direction", "accTitle", "accDescr", "accTitle:", "accDescr:"]

    mutating func read(_ lines: ArraySlice<Substring>) -> Chart.Flow? {
        for line in lines {
            let word = String(line.prefix { !$0.isWhitespace })
            if Self.quiet.contains(word) { continue }
            if word == "subgraph" || (states && word == "state" && line.hasSuffix("{")) {
                group(line.dropFirst(word.count).trimmed)
            } else if line == "end" || (states && line == "}") {
                guard groups.popLast() != nil else { return nil }
            } else if states, word == "note" || line.contains("<<") {
                return nil
            } else {
                var s = Statement(rest: line, states: states)
                guard s.read(into: &self) else { return nil }
            }
        }
        let shown = flow.nodes.count
        return shown > 0 && shown <= 60 && flow.edges.count <= 120 ? flow : nil
    }

    private mutating func group(_ raw: Substring) {
        var title = raw
        if let open = raw.firstIndex(of: "["), raw.hasSuffix("]") { title = raw[raw.index(after: open)...].dropLast() }
        if title.hasSuffix("{") { title = title.dropLast() }
        if let range = title.firstRange(of: " as ") { title = title[..<range.lowerBound] }
        flow.groups.append(Chart.words(title))
        groups.append(flow.groups.count - 1)
    }

    fileprivate mutating func node(_ name: String, text: String?, shape: Chart.Flow.Shape?) -> Int {
        if let i = names[name] {
            if let text { flow.nodes[i].text = text }
            if let shape { flow.nodes[i].shape = shape }
            return i
        }
        names[name] = flow.nodes.count
        flow.nodes.append(.init(text: text ?? name, shape: shape ?? .box, group: groups.last))
        return flow.nodes.count - 1
    }

    fileprivate mutating func link(_ from: [Int], _ to: [Int], _ op: Statement.Link) {
        for a in from { for b in to { flow.edges.append(.init(from: a, to: b, label: op.label, stroke: op.stroke, arrow: op.arrow)) } }
    }

    /// 한 줄: 상자 묶음 화살표 상자 묶음 …
    fileprivate struct Statement {
        struct Link {
            var label: String?
            var stroke: Chart.Flow.Stroke
            var arrow: Bool
        }

        var rest: Substring
        let states: Bool

        mutating func read(into r: inout FlowReader) -> Bool {
            if states, let done = state(into: &r) { return done }
            guard var from = nodes(into: &r) else { return false }
            skip()
            while !rest.isEmpty {
                guard let op = link(), let to = nodes(into: &r) else { return false }
                r.link(from, to, op)
                from = to
                skip()
            }
            return true
        }

        /// "대기 --> 하는 중: 시작", "[*] --> 대기", "대기 : 설명"
        private mutating func state(into r: inout FlowReader) -> Bool? {
            guard let arrow = rest.firstRange(of: "-->") else {
                if rest.hasPrefix("state "), let name = rest.firstRange(of: " as ") {
                    _ = r.node(String(rest[name.upperBound...].trimmed), text: Chart.words(rest.dropFirst(6)[..<name.lowerBound]), shape: .round)
                    return true
                }
                guard let colon = rest.firstIndex(of: ":") else { _ = r.node(String(rest), text: nil, shape: .round); return true }
                _ = r.node(String(rest[..<colon].trimmed), text: Chart.words(rest[rest.index(after: colon)...]), shape: .round)
                return true
            }
            let from = rest[..<arrow.lowerBound].trimmed
            var to = rest[arrow.upperBound...].trimmed, label: String?
            if let colon = to.firstIndex(of: ":") {
                label = Chart.words(to[to.index(after: colon)...])
                to = to[..<colon].trimmed
            }
            let end = { (s: Substring, start: Bool) in s == "[*]" ? (start ? "시작" : "끝") : String(s) }
            let a = r.node(end(from, true), text: nil, shape: from == "[*]" ? .circle : .round)
            let b = r.node(end(to, false), text: nil, shape: to == "[*]" ? .circle : .round)
            r.link([a], [b], Link(label: label, stroke: .plain, arrow: true))
            return true
        }

        private mutating func skip() { rest = rest.drop(while: \.isWhitespace) }

        private mutating func nodes(into r: inout FlowReader) -> [Int]? {
            var list: [Int] = []
            repeat {
                skip()
                guard let one = node(into: &r) else { return nil }
                list.append(one)
                skip()
            } while take("&")
            return list
        }

        private mutating func take(_ s: String) -> Bool {
            guard rest.hasPrefix(s) else { return false }
            rest = rest.dropFirst(s.count)
            return true
        }

        private mutating func node(into r: inout FlowReader) -> Int? {
            var name = ""
            while let c = rest.first, !c.isWhitespace, !"[({>|&\"@".contains(c), !["--", "-.", "==", "~~", "<-", "::"].contains(where: rest.hasPrefix) {
                name.append(c)
                rest.removeFirst()
            }
            guard !name.isEmpty else { return nil }
            var text: String?, shape: Chart.Flow.Shape?
            let kinds: [(String, String, Chart.Flow.Shape)] = [
                ("(((", ")))", .circle), ("((", "))", .circle), ("([", "])", .round), ("[(", ")]", .store), ("[[", "]]", .box), ("[/", "/]", .box), ("[\\", "\\]", .box),
                ("{{", "}}", .diamond), ("[", "]", .box), ("(", ")", .round), ("{", "}", .diamond), (">", "]", .box),
            ]
            if let k = kinds.first(where: { rest.hasPrefix($0.0) }) {
                rest = rest.dropFirst(k.0.count)
                guard let end = closing(k.1) else { return nil }
                text = Chart.words(rest[..<end.lowerBound])
                rest = rest[end.upperBound...]
                shape = k.2
            } else if rest.hasPrefix("@") {
                return nil
            }
            if take(":::") { rest = rest.drop { !$0.isWhitespace && $0 != "-" && $0 != "=" && $0 != "&" } }
            return r.node(name, text: text, shape: shape)
        }

        /// 따옴표 안에 든 괄호는 세지 않는다.
        private func closing(_ sign: String) -> Range<Substring.Index>? {
            var from = rest.startIndex
            if rest.first == "\"", let quote = rest.dropFirst().firstIndex(of: "\"") { from = rest.index(after: quote) }
            return rest[from...].firstRange(of: sign)
        }

        private mutating func link() -> Link? {
            _ = take("<")
            let stroke: Chart.Flow.Stroke
            var label: String?
            let line: String
            if rest.hasPrefix("-.") { (stroke, line) = (.dotted, ".-") } else if rest.hasPrefix("--") { (stroke, line) = (.plain, "--") } else if rest.hasPrefix("==") { (stroke, line) = (.thick, "==") } else if rest.hasPrefix("~~~") { (stroke, line) = (.hidden, "~~") } else { return nil }
            var ink = 0
            while let c = rest.first, c == line.last || (stroke == .dotted && c == ".") { rest.removeFirst(); ink += 1 }
            // "-- 글 -->" 처럼 줄 가운데에 적은 이름표
            if ink == 2, let c = rest.first, !">|xo".contains(c) || (c != ">" && c != "|" && rest.dropFirst().first?.isWhitespace != true) {
                guard let end = rest.firstRange(of: line) else { return nil }
                label = Chart.words(rest[..<end.lowerBound])
                rest = rest[end.lowerBound...]
                while let c = rest.first, "-.=".contains(c) { rest.removeFirst() }
            }
            var arrow = false
            if let c = rest.first, c == ">" || ("xo".contains(c) && rest.dropFirst().first?.isWhitespace == true) {
                arrow = true
                rest.removeFirst()
            }
            skip()
            if take("|") {
                guard let end = rest.firstIndex(of: "|") else { return nil }
                label = Chart.words(rest[..<end])
                rest = rest[rest.index(after: end)...]
            }
            return Link(label: label.flatMap { $0.isEmpty ? nil : $0 }, stroke: stroke, arrow: arrow)
        }
    }
}

/// mermaid 의 sequenceDiagram.
nonisolated struct TalkReader {
    private var talk = Chart.Talk(people: [], steps: [])
    private var names: [String: Int] = [:]
    private static let arrows = ["-->>", "->>", "--x", "-x", "--)", "-)", "-->", "->"]
    private static let parts = ["loop": "되풀이", "alt": "경우", "else": "아니면", "opt": "필요하면", "par": "함께", "and": "그리고", "critical": "꼭", "option": "또는", "break": "멈춤"]

    static func read(_ lines: ArraySlice<Substring>) -> Chart.Talk? {
        var r = TalkReader()
        for line in lines where !r.take(line) { return nil }
        let t = r.talk
        return t.people.isEmpty || t.people.count > 8 || t.steps.isEmpty || t.steps.count > 80 ? nil : t
    }

    private mutating func who(_ name: some StringProtocol, as shown: String? = nil) -> Int {
        let key = String(name.trimmed.drop { "+-".contains($0) })
        if let i = names[key] {
            if let shown { talk.people[i] = shown }
            return i
        }
        names[key] = talk.people.count
        talk.people.append(shown ?? Chart.words(key))
        return talk.people.count - 1
    }

    private mutating func take(_ line: Substring) -> Bool {
        let word = String(line.prefix { !$0.isWhitespace }), rest = line.dropFirst(word.count).trimmed
        switch word.lowercased() {
        case "participant", "actor", "create":
            let body = word == "create" ? rest.drop { !$0.isWhitespace }.trimmed : rest
            if let mid = body.firstRange(of: " as ") { _ = who(body[..<mid.lowerBound], as: Chart.words(body[mid.upperBound...])) } else { _ = who(body) }
            return true
        case "activate", "deactivate", "autonumber", "end", "box", "rect", "title", "title:", "destroy", "acctitle:", "accdescr:": return true
        case "note":
            guard let colon = rest.firstIndex(of: ":"), let spot = ["over ", "right of ", "left of "].first(where: { rest.lowercased().hasPrefix($0) }) else { return false }
            let over = rest[..<colon].dropFirst(spot.count).split(separator: ",").map { who($0) }
            talk.steps.append(.note(over: over, text: Chart.words(rest[rest.index(after: colon)...])))
            return true
        default: break
        }
        if let name = Self.parts[word.lowercased()] {
            talk.steps.append(.part(rest.isEmpty ? name : "\(name) · \(Chart.words(rest))"))
            return true
        }
        guard let (from, to, dashed) = split(line) else { return false }
        let colon = to.firstIndex(of: ":")
        let text = colon.map { Chart.words(to[to.index(after: $0)...]) } ?? ""
        let a = who(from), b = who(to[..<(colon ?? to.endIndex)])
        talk.steps.append(.say(from: a, to: b, text: text, dashed: dashed))
        return true
    }

    private func split(_ line: Substring) -> (Substring, Substring, Bool)? {
        let until = line.firstIndex(of: ":") ?? line.endIndex
        for sign in Self.arrows {
            if let r = line[..<until].firstRange(of: sign) { return (line[..<r.lowerBound], line[r.upperBound...], sign.hasPrefix("--")) }
        }
        return nil
    }
}
