import Foundation

/// 이 컴퓨터에 붙여 둔 다른 컴퓨터 하나.
public struct Peer: Readable, Identifiable {
    public var name: String
    public var isOnline: Bool
    public var running: Int
    public var turns: Int
    /// 닿지 않으면 그 까닭.
    public var fault: String?
    public var id: String { name }

    public init?(_ json: JSON) {
        guard let name = json["name"].line else { return nil }
        self.name = name
        isOnline = json["online"].on
        running = json["running"].int ?? 0
        turns = json["me"].int ?? 0
        fault = json["error"].line
    }

    /// 다른 컴퓨터의 스레드 한 줄. 여기서는 열 수 없다.
    public struct Row: Readable, Identifiable {
        public var thread: Int
        public var title: String
        public var line: String?
        public var phase: Bench.Phase
        /// 어느 컴퓨터의 것인지.
        public var mac: String
        public var id: String { "\(mac):\(thread)" }

        public init?(_ json: JSON) {
            // 이 컴퓨터의 것은 작업실에 이미 있다
            guard !json["here"].on, let thread = json["id"].int, let mac = json["mac"].line, let title = json["title"].line else { return nil }
            self.thread = thread
            self.mac = mac
            self.title = title
            line = json["sub"].line
            phase = Bench.Phase(json["phase"].text)
        }
    }
}

extension API {
    /// 붙여 둔 컴퓨터들에서 하는 중이거나 나를 기다리는 것.
    public static let peerRows = Query<[Peer.Row]>.list(get("/peers/all"), at: "items")
}
