import Foundation

/// 밖에서 생긴 일을 알려 오는 곳(서버, 저장소, 메일 같은 것).
public struct Signal: Readable, Identifiable {
    public enum Move: String, Sendable {
        /// 나에게 먼저 묻는다.
        case ask
        /// 바로 한다.
        case run
    }

    public let id: String
    public var name: String
    public var about: String?
    public var isOn: Bool
    public var move: Move
    /// 마지막으로 살핀 때.
    public var last: Date?
    public var error: String?
    /// 지켜볼 것이 아직 없다. 줄을 숨긴다.
    public var isEmpty: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["label"].line ?? id
        about = json["about"].line
        isOn = json["on"].on
        move = json["do"].text.flatMap(Move.init) ?? .ask
        last = json["last"].date
        error = json["error"].line
        isEmpty = json["empty"].on
    }
}

/// 멈추면 알려 주기로 한 서버나 사이트.
public struct Watched: Readable, Identifiable {
    public enum Move: String, Sendable { case tell = "notify", ask, run }

    public let id: String
    public var name: String
    public var url: String?
    public var move: Move
    /// 내가 더한 것.
    public var isMine: Bool
    public var isDown: Bool
    /// 언제부터 멈춰 있나.
    public var since: String?

    public init?(_ json: JSON) {
        guard let id = json["id"].text else { return nil }
        self.id = id
        name = json["label"].line ?? id
        url = json["url"].text
        move = json["do"].text.flatMap(Move.init) ?? .ask
        isMine = json["mine"].on
        isDown = json["down"].on
        since = json["since"].text
    }
}

/// 이 컴퓨터에서 돌고 있어 지켜볼 만한 것.
public struct Program: Readable, Identifiable {
    public let id: Int
    public var name: String

    public init?(_ json: JSON) {
        guard let port = json["port"].int else { return nil }
        id = port
        name = json["label"].line ?? json["proc"].line ?? "\(port)"
    }
}

/// 신호 화면에 놓일 것 모두.
public struct SignalPage: Readable {
    public var sources: [Signal]
    public var watched: [Watched]
    public var found: [Program]
    /// 찾은 것을 지켜볼지 물어볼 때다.
    public var isOffering: Bool

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        sources = json["sources"].all()
        watched = json["servers"].all()
        found = json["found"].all()
        isOffering = json["offer"].on
    }
}
