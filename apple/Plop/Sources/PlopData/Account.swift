import Foundation

/// AI 하나에 로그인해 둔 계정. 앞 계정이 다 차면 같은 AI 의 다음 계정이 이어받는다.
public struct Account: Readable, Identifiable {
    public enum State: Sendable, Hashable { case ready, signedOut, unknown }

    /// 본체가 엔진을 부르는 이름과 같다.
    public let id: String
    public var ai: AI
    public var name: String
    public var state: State
    /// 처음부터 있던 계정. 목록에서 뺄 수 없다.
    public var isFirst: Bool
    /// 로그인 대신 열쇠로 쓴다.
    public var isKey: Bool
    /// 이 AI 의 일을 맡고 있다.
    public var isChosen: Bool
    /// 앞 계정이 다 차면 이어받는다.
    public var standsBy: Bool

    public init?(_ json: JSON) {
        guard let id = json["name"].text, let ai = AI(engine: json["provider"].text) else { return nil }
        self.id = id
        self.ai = ai
        name = json["label"].line ?? ai.name
        state =
            switch json["state"].text {
            case "ready": .ready
            case "login": .signedOut
            default: .unknown
            }
        isFirst = json["main"].on
        isKey = json["auth"].text == "api_key"
        isChosen = json["preferred"].on
        standsBy = json["enabled"].on && !json["preferred"].on
    }
}

/// 늘 쓰는 셋 말고 이 컴퓨터에서 더 찾은 AI, 또는 주소로 붙여 둔 AI.
public struct OtherAI: Readable, Identifiable {
    public let id: String
    public var name: String
    public var isOn: Bool
    /// 지금 붙일 수 있다. 아니면 까닭이 `line` 에 있다.
    public var canJoin: Bool
    public var line: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["name"].line ?? id
        isOn = json["state"].text == "attached"
        canJoin = json["state"].text == "can"
        line = json["say"].line
    }
}
