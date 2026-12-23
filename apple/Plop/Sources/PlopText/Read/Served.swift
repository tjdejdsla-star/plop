import PlopData

nonisolated extension Writing {
    /// 본체가 덩이로 나눠 준 글({"title", "blocks": […]}). 모르는 갈래의 덩이는 글만 살려 문단으로 보인다.
    public init(served json: JSON) {
        var heads = 0, fold: Int?
        let list = json["blocks"].list.isEmpty ? json.list : json["blocks"].list
        let blocks = list.enumerated().compactMap { _, item -> Block? in
            guard let body = Self.body(item) else { return nil }
            defer { heads += 1 }
            let inside = item["in_fold"].bool == true
            if !inside { fold = nil }
            if case .heading(let h) = body, h.folds { fold = heads }
            let under = inside ? fold : nil
            guard item["t"].text == "li" else { return Block(id: heads, body, under: under) }
            return Block(id: heads, body, depth: min(max(item["depth"].int ?? 0, 0), 8) + 1, under: under)
        }
        self.init(title: json["title"].text, blocks: blocks)
    }

    private static func body(_ b: JSON) -> Block.Body? {
        let text = b["text"].text ?? ""
        let inline = InlineReader.read(text)
        switch b["t"].text ?? "" {
        case "h": return text.isEmpty ? nil : .heading(.init(level: min(max(b["level"].int ?? 2, 1), 4), text: inline, folds: b["fold"].bool == true))
        case "li": return .item(b["n"].int.map(Block.Mark.number) ?? .dot, inline)
        case "callout": return .callout(.init(kind: b["kind"].text.flatMap(Block.Callout.Kind.init) ?? .note, label: b["label"].text, text: inline))
        case "code": return text.isEmpty ? nil : drawn(text, language: b["lang"].text)
        case "table":
            var rows = b["rows"].list.map { $0.list.map { InlineReader.read($0.text ?? "") } }
            guard !rows.isEmpty else { return nil }
            let head = b["head"].bool == true ? rows.removeFirst() : nil
            return .table(.init(head: head, rows: rows))
        case "img": return b["url"].text.map { .picture(.init(source: $0, alt: b["alt"].text ?? "")) }
        case "flow":
            let steps = b["steps"].list.compactMap(step)
            return steps.isEmpty ? (text.isEmpty ? nil : .code(.init(text: text))) : .steps(steps)
        case "quote": return inline.isEmpty ? nil : .paragraph(inline)
        default: return inline.isEmpty ? nil : .paragraph(inline)
        }
    }

    /// 그림으로 적은 코드는 그림으로.
    private static func drawn(_ text: String, language: String?) -> Block.Body {
        if language == "mermaid", let chart = Chart.read(text) { return .chart(chart) }
        return .code(.init(language: language, text: text))
    }

    private static func step(_ s: JSON) -> Block.Step? {
        let title = InlineReader.read(s["title"].text ?? "")
        guard !title.isEmpty else { return nil }
        return Block.Step(title: title, more: s["sub"].text.map { InlineReader.read($0) }, branches: s["branch"].list.compactMap(step))
    }
}
