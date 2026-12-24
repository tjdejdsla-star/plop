import Foundation

/// 이 컴퓨터에 이어 둔 AI 하나.
public struct Engine: Readable, Identifiable {
    public enum Link: Sendable, Hashable {
        case ready
        case signIn
        case install
        case missing
    }

    /// 고를 수 있는 모델.
    public struct Model: Sendable, Hashable, Identifiable {
        public var id: String
        public var name: String
        /// 무엇에 좋은지 짧게("가장 똑똑하게").
        public var title: String?
        public var note: String?
        public var efforts: [Effort]
    }

    public struct Tired: Sendable, Hashable, Identifiable {
        public var id: String
        public var until: Date?
    }

    public let id: String
    public var ai: AI
    public var name: String
    public var link: Link
    /// 지금 어떤지 말로.
    public var line: String?
    /// 눌러서 고칠 수 있으면 그 일과 단추의 글.
    public var fix: API.EngineAct?
    public var fixLabel: String?
    public var isBusy: Bool
    public var isHidden: Bool
    /// 이 AI 를 잇는 길이 따로 있다. 덧붙인 계정과 로컬 모델에는 없다.
    public var hasWay: Bool
    /// 본체가 일을 맡길 수 있다고 보는 것. 로그인이 남은 것도 든다.
    public var isUsable: Bool
    /// 사용량이 다 되어 쉬는 때까지.
    public var restsUntil: Date?
    public var restLine: String?
    /// 저만 한도에 닿은 모델과 풀리는 때.
    public var tired: [Tired]
    public var whyOff: String?
    /// 다른 AI 보다 잘하는 일들.
    public var good: [String]
    public var models: [Model]

    public init?(_ json: JSON) {
        guard let id = json["name"].text ?? json["id"].text, let ai = AI(engine: id) else { return nil }
        self.id = id
        self.ai = ai
        name = json["label"].line ?? json["title"].line ?? (ai == .local ? id : ai.name)
        let way = json["link"]
        link = Self.link(way["state"].text ?? json["state"].text, isReady: json["ok"].on)
        line = way["say"].line ?? json["say"].line ?? way["note"].line
        fix = way["action"]["do"].text.flatMap(API.EngineAct.init)
        fixLabel = way["action"]["label"].line
        isBusy = way["busy"].on || json["busy"].on
        isHidden = way["hide"].on
        hasWay = way["state"].text != nil
        isUsable = json["ok"].on
        restsUntil = json["rest_until"].date ?? json["cool"].date
        restLine = json["rest"].line
        tired = json["models_cool"].fields.map { Tired(id: $0.key, until: $0.value.date) }.sorted { $0.id < $1.id }
        whyOff = json["off_why"].line
        good = json["good"].list.compactMap(\.line)
        models = json["choices"].list.compactMap { c in
            guard let id = c["id"].text, let name = c["name"].line ?? c["title"].line else { return nil }
            return Model(id: id, name: name, title: c["title"].line, note: c["note"].line, efforts: c["efforts"].list.compactMap { Effort(said: $0.text ?? $0["id"].text) })
        }
    }

    private static func link(_ state: String?, isReady: Bool) -> Link {
        switch state {
        case "ready": .ready
        case "login": .signIn
        case "install": .install
        case "none": .missing
        default: isReady ? .ready : .signIn
        }
    }

    public var canWork: Bool { link == .ready && restsUntil == nil && whyOff == nil }
}

extension Engine {
    /// 그 모델이 받는 공들이는 정도. 모델을 고르지 않았으면 이 AI 의 것 모두.
    public func efforts(of model: String?) -> [Effort] {
        guard let model else { return Effort.allCases.filter { one in models.contains { $0.efforts.contains(one) } } }
        return models.first { $0.id == model }?.efforts ?? []
    }

    /// 이 AI 가 맡은 일이면 그 자리. 이제 고를 수 없는 모델과 정도는 비워 둔다.
    public func seat(of worker: Worker) -> Engines.Seat? {
        guard ai == worker.ai else { return nil }
        let model = worker.model.flatMap { name in models.first { Worker.short($0.id, ai: ai) == name || $0.name == name }?.id }
        return Engines.Seat(engine: id, model: model, effort: worker.effort.flatMap { efforts(of: model).contains($0) ? $0 : nil })
    }
}

extension Engine.Model {
    /// 손수 더해서 이름만 아는 모델.
    public init(named id: String) { self.init(id: id, name: id, efforts: []) }
}

/// 이어 둔 AI 들과, 누구에게 무엇을 맡기는지.
public struct Engines: Readable {
    public enum Role: String, Sendable, CaseIterable { case talk, plan, work }
    /// 가장 잘할 것을 고르나, 정한 차례대로 하나.
    public enum Choosing: String, Sendable, CaseIterable { case best, order }
    public enum Saving: String, Sendable, CaseIterable { case quality, balance, save }

    /// 차례 하나에 앉은 AI.
    public struct Seat: Sendable, Hashable, Identifiable {
        public var engine: String
        public var model: String?
        public var effort: Effort?
        public var id: String { "\(engine):\(model ?? "")" }
        /// 본체가 맡길 때 쓰는 이름("claude", "gemini:모델").
        public var key: String { model.map { "\(engine):\($0)" } ?? engine }

        public init(engine: String, model: String? = nil, effort: Effort? = nil) {
            self.engine = engine
            self.model = model
            self.effort = effort
        }

        var body: JSON {
            model == nil && effort == nil ? .string(engine) : ["engine": .string(engine), "model": JSON(model), "effort": JSON(effort?.rawValue)]
        }
    }

    public var all: [Engine]
    public var roles: [Role: [Seat]]
    public var choosing: Choosing
    public var saving: Saving
    /// 맡기는 규칙을 적은 파일이 깨졌을 때의 한 줄.
    public var fault: String?

    public init?(_ json: JSON) {
        // 없는 로컬 모델은 잇는 목록에서만 숨기라고 따로 적혀 온다
        let hidden = Set(json["connect"]["tools"].list.filter { $0["hide"].on }.compactMap { $0["id"].text })
        all = json["engines"].all().map { (engine: Engine) in
            var engine = engine
            if hidden.contains(engine.id) { engine.isHidden = true }
            return engine
        }
        guard !all.isEmpty else { return nil }
        roles = [:]
        for role in Role.allCases {
            roles[role] = json["roles"][role.rawValue].list.compactMap { s in
                (s["engine"].text ?? s.text).map { Seat(engine: $0, model: s["model"].text, effort: Effort(said: s["effort"].text)) }
            }
        }
        choosing = json["route"]["mode"].text.flatMap(Choosing.init) ?? .best
        saving = json["route"]["save"].text.flatMap(Saving.init) ?? .balance
        fault = json["config_error"].line
    }
}
