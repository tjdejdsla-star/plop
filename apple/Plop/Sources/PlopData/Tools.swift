import Foundation

/// 붙여 쓰는 것 하나: 도구(MCP), 할 줄 아는 일(스킬), 언어.
public struct Tool: Readable, Identifiable {
    public enum Kind: String, Sendable { case server = "mcp", skill = "skills", language = "lang", ai, addon }
    public enum State: String, Sendable {
        case ready, unknown
        case signIn = "login"
        /// 아직 받지 않았다.
        case absent = "install"
    }

    public let id: String
    public var kind: Kind
    public var name: String
    public var about: String?
    /// 사람이 붙인 것. 아니면 plop 에 딸려 온 것.
    public var isMine: Bool
    public var isOn: Bool
    public var state: State
    public var fault: String?
    public var hasNew: Bool
    public var canSwitch: Bool
    public var canDelete: Bool
    /// 로그인이 풀렸을 때 다시 로그인하는 곳.
    public var door: URL?

    public init?(_ json: JSON) {
        guard let id = json["id"].text, let kind = json["kind"].text.flatMap(Kind.init) else { return nil }
        self.id = id
        self.kind = kind
        name = json["name"].line ?? id
        about = json["about"].line
        isMine = json["from"].text != "plop"
        isOn = json["on"].on
        state = json["state"].text.flatMap(State.init) ?? .ready
        fault = json["last_fail"].line
        hasNew = json["update"].on
        canSwitch = json["can"]["toggle"].on
        canDelete = json["can"]["delete"].on
        door = json["open"].text.flatMap(URL.init)
    }
}

public struct ToolPage: Readable {
    public var tools: [Tool]
    /// 붙은 도구들이 도는지 알아보는 중이다.
    public var isLooking: Bool
    /// 알아보지 못한 까닭.
    public var fault: String?
    /// 받아서 살펴보고 붙일지 묻는 것(`ToolDraft`)의 번호.
    public var waiting: [String]

    public init?(_ json: JSON) {
        guard case .array = json["items"] else { return nil }
        tools = json["items"].all()
        waiting = json["cards"].list.compactMap { $0["ref"].text }.filter { $0.hasPrefix("add:") }.map { String($0.dropFirst(4)) }
        isLooking = json["mcp"]["busy"].on
        fault = json["mcp"]["error"].line
    }
}

/// 받아 온 것. 무엇을 하는지 살펴본 뒤 붙일지 정한다.
public struct ToolDraft: Readable, Identifiable {
    public let id: String
    public var name: String
    public var kind: String?
    /// 아직 살펴보는 중이다.
    public var isReading: Bool
    public var does: String?
    public var risk: String?
    public var needs: String?
    public var isUpdate: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["name"].line ?? json["from"].line ?? id
        kind = json["kind_label"].line
        isReading = json["state"].text == "thinking"
        does = json["does"].line
        risk = json["risk"].line
        needs = json["needs_label"].line
        isUpdate = json["update_of"].on
    }
}

/// AI 하나가 어느 도구를 늘 들고 있나.
public struct ToolPick: Readable, Identifiable {
    public enum Use: Hashable, Sendable { case auto, always, never }
    public var id: String { name }
    public var name: String
    public var use: Use
    public var isOff: Bool

    public init?(_ json: JSON) {
        guard let name = json["name"].text else { return nil }
        self.name = name
        use = json["use"].bool.map { $0 ? .always : .never } ?? .auto
        isOff = json["off"].on
    }
}

// MARK: - 바깥 서비스

/// 캘린더, 메일, 드라이브.
public struct Connector: Readable, Identifiable {
    public enum State: String, Sendable { case on, off, paused, unknown }
    public let id: String
    public var name: String
    public var state: State
    /// 할 수 있는 일들.
    public var can: [String]
    /// 잇는 법.
    public var how: String?

    public init?(_ json: JSON) {
        guard let id = json["kind"].text else { return nil }
        self.id = id
        name = json["label"].line ?? id
        state = json["state"].text.flatMap(State.init) ?? .unknown
        can = json["can"].texts
        how = json["how"].line
    }
}

/// 잇는 중인 서비스 하나.
public struct Joining: Readable {
    public var isReady: Bool
    public var line: String?
    public var how: String?
    public var url: URL?

    public init?(_ json: JSON) {
        guard let state = json["state"].text else { return nil }
        isReady = state == "ready"
        line = json["text"].line
        how = json["card"]["place"]["how"].line
        url = json["card"]["place"]["url"].text.flatMap(URL.init)
    }
}

/// 메신저 봇.
public struct Bot: Readable {
    public enum State: String, Sendable { case none, waiting, linked }
    public var state: State
    public var name: String?
    public var isOn: Bool
    public var fault: String?
    /// 봇을 만드는 차례.
    public var steps: [String]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        state = json["linked"].on ? .linked : json["state"].text == "waiting" ? .waiting : .none
        name = json["bot"].text
        isOn = json["on"].on
        fault = json["error"].line
        steps = json["steps"].texts
    }
}

/// 이 컴퓨터에서 직접 로그인한 Google 계정들. 컴퓨터 앞에서만 보인다.
public struct GoogleBook: Readable {
    public struct Account: Readable, Identifiable {
        public let id: String
        public var mail: String
        public var label: String?
        public var services: [String]
        public var isFirst: Bool
        /// 로그인이 풀렸다.
        public var isStale: Bool

        public init?(_ json: JSON) {
            guard let id = json["uid"].text else { return nil }
            self.id = id
            mail = json["email"].text ?? id
            label = json["label"].line
            services = json["services"].texts
            isFirst = json["default"].on
            isStale = json["stale"].on
        }
    }

    public var accounts: [Account]
    /// 로그인에 쓸 앱이 이 컴퓨터에 등록되어 있다.
    public var isReady: Bool
    /// 브라우저에서 로그인을 마치기를 기다린다.
    public var isWaiting: Bool
    public var line: String?

    public init?(_ json: JSON) {
        let json = json["google"]
        guard case .object = json else { return nil }
        accounts = json["accounts"].all()
        isReady = json["registered"].on || !accounts.isEmpty
        isWaiting = json["pending"].on
        line = json["error"].line ?? json["message"].line
    }
}

/// 회사나 학교 망에서 밖으로 나갈 때 거치는 곳.
public struct NetGate: Readable {
    /// 사람이 적어 둔 주소.
    public var own: String?
    /// macOS 의 설정에서 읽은 주소.
    public var system: String?
    /// 지금 쓰는 주소.
    public var using: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        own = json["via"].text == "manual" ? json["proxy"].text : nil
        system = json["system"].text
        using = json["using"].text
    }
}
