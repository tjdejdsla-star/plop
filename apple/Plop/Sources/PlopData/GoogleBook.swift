import Foundation

/// 플롭이 일할 때 쓰는 계정들. AI 계정과, 메일과 Drive 에 쓰는 Google 계정이 함께 온다.
public struct AccountBook: Readable {
    public var ai: [Account]
    /// 옛 본체는 보내지 않는다.
    public var google: GoogleBook?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        ai = json["items"].all()
        google = GoogleBook(json)
    }
}

/// 이 컴퓨터에서 직접 로그인한 Google 계정들. 바꾸는 것은 컴퓨터 앞에서만 된다.
public struct GoogleBook: Readable {
    public struct Account: Sendable, Hashable, Identifiable {
        public let id: String
        /// 밖에서는 가려져 온다.
        public var mail: String?
        public var label: String?
        public var services: [String]
        public var isFirst: Bool
        /// 로그인이 풀렸다.
        public var isStale: Bool

        /// 밖에서는 이름이 없어 자리로 가른다.
        init(_ json: JSON, at place: Int) {
            id = json["uid"].text ?? "\(place)"
            mail = json["email"].line
            label = json["label"].line
            services = json["services"].texts
            isFirst = json["default"].on
            isStale = json["stale"].on
        }
    }

    /// 마지막으로 시작한 로그인이 어떻게 되었나.
    public struct Last: Sendable, Hashable {
        public enum State: Sendable, Hashable { case waiting, done, over }
        public var id: String?
        public var state: State
        public var line: String?
    }

    public var accounts: [Account]
    /// 로그인에 쓸 앱이 이 컴퓨터에 등록되어 있다.
    public var isReady: Bool
    /// 브라우저에서 로그인을 마치기를 기다린다.
    public var isWaiting: Bool
    /// 이 컴퓨터 앞에서 보고 있다.
    public var isHere: Bool
    /// 읽지 못한 까닭.
    public var fault: String?
    public var last: Last?

    public init?(_ json: JSON) {
        let json = json["google"]
        guard case .object = json else { return nil }
        accounts = json["accounts"].list.enumerated().map { Account($1, at: $0) }
        isReady = json["registered"].on || !accounts.isEmpty
        isWaiting = json["pending"].on
        isHere = json["local"].on
        fault = json["error"].line
        if let state = json["last"]["state"].text {
            let now: Last.State = state == "waiting" ? .waiting : ["done", "again", "partial"].contains(state) ? .done : .over
            last = Last(id: json["last"]["id"].text, state: now, line: json["last"]["message"].line)
        }
    }
}

/// 시작한 Google 로그인. 이 주소를 브라우저로 연다.
public struct GoogleDoor: Readable {
    public let id: String?
    public let url: URL?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        id = json["id"].text
        url = json["url"].text.flatMap(URL.init)
    }
}
