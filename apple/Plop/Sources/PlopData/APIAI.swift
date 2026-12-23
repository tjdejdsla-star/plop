import Foundation

// MARK: - 계정과 더 찾은 AI

extension API {
    /// 로그인했는지는 AI 마다 물어야 해서 몇 초 걸린다.
    public static let accounts = Query<[Account]>.list(get("/engines/accounts", ["provider": "all"], patience: 60), at: "items")
    /// 로그인했는지를 처음부터 다시 물어본 것.
    public static let accountsAgain = Query<[Account]>.list(get("/engines/accounts", ["provider": "all", "fresh": "1"], patience: 60), at: "items")

    public enum AccountAct: String, Sendable { case select, login, remove }
    /// 답은 이어서 할 일을 적은 말이다("Mac 에서 로그인한 뒤 …").
    public static func account(_ id: String, _ act: AccountAct) -> Query<String> {
        saying(post("/engines/accounts/\(escape(id))/\(act.rawValue)", patience: 60))
    }
    /// 열쇠를 주면 로그인 대신 그것으로 쓴다. 열쇠는 이 컴퓨터 앞에서만, Gemini 만 받는다.
    public static func add(account name: String, of ai: AI, key: String? = nil) -> Query<String> {
        saying(
            post(
                "/engines/accounts",
                [
                    "provider": .string(ai.rawValue), "label": .string(name), "auth": .string(key == nil ? "login" : "api_key"),
                    "api_key": JSON(key),
                ], patience: 60))
    }
    /// Claude 의 계정들이 이어받는 차례. 모두 적어야 한다.
    public static func order(accounts ids: [String]) -> Call { post("/engines/accounts/order", ["names": JSON(ids)]) }

    public static let otherAIs = Query<[OtherAI]>.list(get("/engines/more"), at: "items")
    public static let findOtherAIs = post("/engines/more/scan", patience: 60)
    public static func set(otherAI id: String, on: Bool) -> Call { post("/engines/\(on ? "attach" : "detach")", ["id": .string(id)], patience: 60) }
    /// 주소를 아는 AI(OpenAI 와 같은 말을 쓰는 것)를 붙인다. `key` 는 키 보관소에 둔 이름.
    public static func add(ai name: String, at address: String, model: String?, key: String?) -> Call {
        post("/engines/attach", ["name": .string(name), "base_url": .string(address), "model": JSON(model), "key": JSON(key)], patience: 60)
    }

    static func saying(_ call: Call) -> Query<String> { Query(call) { $0["say"].text ?? "" } }
}

// MARK: - 역할과 모델

extension API {
    /// 여러 역할을 한 번에. 하나라도 비면 본체가 모두 거절한다.
    public static func set(roles: [Engines.Role: [Engines.Seat]]) -> Call {
        let fields = roles.map { ($0.key.rawValue, JSON.array($0.value.map(\.body))) }
        return post("/engines", ["roles": .object(Dictionary(fields) { $1 })])
    }
    /// 목록에 없는 모델을 이름으로 더하거나 뺀다.
    public static func set(model id: String, of engine: String, on: Bool) -> Call {
        post("/models/custom", ["engine": .string(engine), "id": .string(id), "on": .bool(on)])
    }
    /// 이 AI 가 왜 안 되는지 살펴본 글.
    public static func checkup(engine: String) -> Query<String> { Query(get("/engines/\(escape(engine))/diag", patience: 90)) { $0["text"].text } }
}

// MARK: - 쓴 양

extension API {
    public static func spent(days: Int) -> Query<Spent> { Query(get("/usage/report", ["days": String(days)])) }
}

// MARK: - 권한

extension API {
    /// 여러 항목을 한 번에.
    public static func set(modes: [String: Permission.Mode]) -> Call {
        post("/permissions", ["modes": .object(modes.mapValues { .string($0.rawValue) })])
    }

    /// 이 Mac 앞에서만 답한다.
    public static let access = Query<Access>(get("/internal/direct/access"))
    /// macOS 가 묻게 하거나, 이미 답했으면 고치는 자리를 연다.
    public static func open(access door: Access.Door) -> Call {
        var call = post("/internal/direct", ["action": "settings", "pane": .string(door.rawValue)])
        call.headers["x-plop-settings"] = "direct"
        return call
    }
}

// MARK: - 나와 언어

extension API {
    public static let me = Query<AboutMe>(get("/me"))
    public static func remember(_ text: String, kind: String?) -> Call { post("/me", ["text": .string(text), "kind": JSON(kind)]) }
    public static func edit(fact id: Int, text: String? = nil, kind: String? = nil, isPinned: Bool? = nil) -> Call {
        post("/me/\(id)", ["text": JSON(text), "kind": JSON(kind), "pin": JSON(isPinned)])
    }
    public static func forget(fact id: Int) -> Call { post("/me/\(id)/forget") }
    public static let forgetAllFacts = post("/me/forget", ["all": true])
    public static let bringFactsBack = post("/me/undo")
    public static func set(memory on: Bool) -> Call { post("/me/settings", ["on": .bool(on)]) }
    public static func set(learning: AboutMe.Learning) -> Call { post("/me/settings", ["learn": .string(learning.rawValue)]) }
    /// 기억할지 물어본 것에 답한다.
    public static func settle(maybe id: Int, keep: Bool) -> Call { post("/me/maybe/\(id)", ["keep": .bool(keep)]) }

    public static func set(language: Language) -> Call { post("/i18n", ["lang": .string(language.rawValue)]) }
}
