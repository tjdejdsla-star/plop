import Foundation

/// 며칠 동안 쓴 양. 날마다, 모델마다, 프로젝트마다 나눠 본다.
public struct Spent: Readable {
    public struct Day: Sendable, Equatable, Identifiable {
        public var date: Date
        public var runs: Int
        public var tokens: Int
        public var id: Date { date }
    }

    public struct Part: Sendable, Equatable, Identifiable {
        /// 프로젝트가 없는 일은 nil.
        public var name: String?
        public var ai: AI?
        public var runs: Int
        /// 모두 가운데 이만큼(0~1).
        public var share: Double
        public var id: String { "\(ai?.rawValue ?? "")|\(name ?? "")" }
    }

    public var runs: Int
    /// 오래된 날부터.
    public var days: [Day]
    /// 많이 쓴 것부터.
    public var models: [Part]
    public var projects: [Part]

    public init?(_ json: JSON) {
        guard case .object = json, json["total"]["runs"].int != nil else { return nil }
        runs = json["total"]["runs"].int ?? 0
        days = json["by_day"].list.compactMap { d in
            Self.date(d["day"].text).map { Day(date: $0, runs: d["runs"].int ?? 0, tokens: d["tokens"].int ?? 0) }
        }
        let all = Double(max(json["total"]["tokens"].int ?? 0, 1))
        models = json["by_model"].list.compactMap { m in
            guard let ai = AI(engine: m["engine"].text, model: m["model"].text) else { return nil }
            return Self.part(m, Worker.short(m["model"].text ?? "", ai: ai) ?? ai.name, ai, of: all)
        }
        projects = json["by_project"].list.map { p in
            // 본체는 프로젝트가 없는 일을 괄호 안의 말로 준다
            Self.part(p, p["project"].text.flatMap { $0.hasPrefix("(") ? nil : $0 }, nil, of: all)
        }
        models = Self.merged(models)
        projects = Self.merged(projects)
    }

    private static func part(_ json: JSON, _ name: String?, _ ai: AI?, of all: Double) -> Part {
        Part(name: name, ai: ai, runs: json["runs"].int ?? 0, share: Double(json["tokens"].int ?? 0) / all)
    }

    /// 공들이는 정도만 다른 같은 모델은 한 줄로 모은다.
    private static func merged(_ parts: [Part]) -> [Part] {
        var all: [String: Part] = [:]
        for part in parts {
            all[part.id, default: Part(name: part.name, ai: part.ai, runs: 0, share: 0)].runs += part.runs
            all[part.id]?.share += part.share
        }
        return all.values.sorted { ($0.share, $1.id) > ($1.share, $0.id) }
    }

    private static func date(_ text: String?) -> Date? {
        guard let parts = text?.split(separator: "-").compactMap({ Int($0) }), parts.count == 3 else { return nil }
        return Calendar(identifier: .gregorian).date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
    }
}
