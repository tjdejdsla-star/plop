import Foundation

/// 어느 AI 인가. 색 점은 이것 하나로 정한다.
public enum AI: String, Sendable, Hashable, Codable, CaseIterable {
    case claude, codex, gemini
    /// 내 컴퓨터 안에서 도는 것과 손수 더한 것.
    case local

    /// 엔진 이름이나 모델 이름 어느 쪽으로 와도 알아본다. 둘 다 없으면 nil.
    public init?(engine: String?, model: String? = nil) {
        let words = "\(engine ?? "") \(model ?? "")".lowercased()
        if let known = Self.known(in: words) {
            self = known
        } else if words.allSatisfy(\.isWhitespace) || words.hasPrefix("tool") {
            return nil
        } else {
            self = .local
        }
    }

    /// 누구나 아는 셋 가운데 하나인지. 사람 이름이나 "plop" 도 오는 칸에는 이것만 쓴다.
    static func known(in words: String) -> AI? {
        let words = words.lowercased()
        let has = { (names: [String]) in names.contains { words.contains($0) } }
        if has(["claude", "opus", "sonnet", "haiku", "fable"]) { return .claude }
        if has(["gemini", "agy"]) { return .gemini }
        return has(["codex", "gpt", "openai"]) ? .codex : nil
    }

    public var name: String {
        switch self {
        case .claude: "Claude"
        case .codex: "Codex"
        case .gemini: "Gemini"
        case .local: say("내 컴퓨터 AI")
        }
    }
}

/// 공들이는 정도.
public enum Effort: String, Sendable, Hashable, Codable, CaseIterable, Comparable {
    case low, medium, high, xhigh, max

    /// "high" 로도, "높음" 으로도 온다.
    public init?(said text: String?) {
        guard let text else { return nil }
        if let known = Self(rawValue: text.lowercased()) {
            self = known
        } else if let i = ["낮음", "보통", "높음", "아주 높음", "최대"].firstIndex(of: text) {
            self = Self.allCases[i]
        } else {
            return nil
        }
    }

    public var name: String {
        switch self {
        case .low: say("낮음")
        case .medium: say("보통")
        case .high: say("높음")
        case .xhigh: say("아주 높음")
        case .max: say("최대")
        }
    }

    public static func < (a: Self, b: Self) -> Bool {
        (allCases.firstIndex(of: a) ?? 0) < (allCases.firstIndex(of: b) ?? 0)
    }
}

/// 누가 하나: AI, 모델, 공들이는 정도.
public struct Worker: Readable, Hashable {
    public var ai: AI
    public var model: String?
    public var effort: Effort?
    /// 본체가 적은 모델 이름 그대로("GPT-6-astra"). `model` 은 이것을 줄인 것이다.
    public var label: String?

    public init(ai: AI, model: String? = nil, effort: Effort? = nil) {
        self.ai = ai
        self.model = model
        self.effort = effort
    }

    /// 일, 단계, 스레드의 걸음, 고른 것(`pick`)마다 칸 이름이 조금씩 다르다.
    public init?(_ json: JSON) {
        let named = AI(engine: json["ai"].text ?? json["engine"].text, model: json["model"].text)
        guard let ai = named ?? json["who"].text.flatMap(AI.known) else { return nil }
        self.ai = ai
        let said = json["model_label"].text ?? json["model"].text
        model = said.flatMap { Self.short($0, ai: ai) }
        label = model == nil ? nil : said.map { Self.full($0, ai: ai) }
        effort = Effort(said: json["effort"].text) ?? Effort(said: json["effort_label"].text)
    }

    /// 색 점 옆에 적는 글. 점이 이미 AI 를 말하므로 이름은 모델을 모를 때만 적는다.
    public var line: String {
        [model ?? ai.name, effort?.name].compactMap(\.self).joined(separator: " · ")
    }

    /// 모델 이름을 줄이지 않은 글. 일 화면처럼 자리가 넓은 데서 쓴다.
    public var whole: String {
        [label ?? model ?? ai.name, effort?.name].compactMap(\.self).joined(separator: " · ")
    }

    /// AI 이름부터 적은 글. 색 점이 없는 줄에서 쓴다.
    public var named: String {
        [ai.name, ai == .codex ? label : model, effort?.name].compactMap(\.self).joined(separator: " · ")
    }

    /// 목록의 줄에는 Codex 만 어느 모델이 했는지 적는다. 나머지는 nil.
    public var codex: String? { ai == .codex ? label : nil }

    private static let names = [
        "opus", "sonnet", "haiku", "fable", "argon", "carbon", "neon", "helium", "hydrogen", "flash", "gemma", "qwen",
    ]

    /// 앞에 붙은 AI 이름만 뗀다: "Gemini Carbon" → "Carbon".
    static func full(_ model: String, ai: AI) -> String {
        let family = ai.name + " "
        if model.lowercased().hasPrefix(family.lowercased()) { return String(model.dropFirst(family.count)) }
        return model.lowercased().hasPrefix("gpt-") ? "GPT-" + model.dropFirst(4) : model
    }

    /// "claude-opus-5-6" → "Opus", "gpt-5.6-codex" → "GPT-5.6".
    static func short(_ model: String, ai: AI) -> String? {
        let low = model.lowercased()
        if let name = names.first(where: low.contains) { return name.prefix(1).uppercased() + name.dropFirst() }
        if low.hasPrefix("gpt-") { return "GPT-" + low.dropFirst(4).prefix { $0 != "-" } }
        // AI 이름만 온 것은 모델을 모르는 것이다
        return [ai.rawValue, ai.name.lowercased(), "default", "auto", "모델 미확인"].contains(low) ? nil : model
    }
}
