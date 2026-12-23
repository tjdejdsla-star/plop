import Foundation

/// 내 차례 화면에서 답할 것 아래에 놓이는 것들: 안 본 결과, 나중에 볼 것, 소식.
public struct Inbox: Readable {
    /// 안 본 결과 하나. 같은 스레드(또는 같은 이름)의 것은 하나로 접고 앞의 것을 `older` 에 둔다.
    public struct Result: Sendable, Equatable, Identifiable {
        public let id: String
        public var chat: Chat?
        public var job: Int?
        public var title: String
        public var at: Date?
        public var count: Int
        public var older: [Old]
    }

    public struct Old: Sendable, Equatable, Identifiable {
        public let id: Int
        public var title: String
        public var at: Date?
    }

    public var results: [Result]
    public var later: [Chat]
    public var news: [News]

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        let threads = json["new"].list.compactMap { d in
            Chat(d).map {
                Result(
                    id: d["key"].text ?? "t:\($0.id)", chat: $0, job: $0.end?.job, title: $0.title, at: $0.updated, count: d["n"].int ?? 1,
                    older: Self.older(d))
            }
        }
        let loose = json["new_loose"].list.compactMap { d -> Result? in
            guard let job = d["job"].ref, let title = d["title"].line else { return nil }
            return Result(
                id: d["key"].text ?? "j:\(job)", chat: nil, job: job, title: title, at: d["at"].date, count: d["n"].int ?? 1, older: Self.older(d))
        }
        results = (threads + loose).sorted { ($0.at ?? .distantPast) > ($1.at ?? .distantPast) }
        later = json["later"].all()
        news = json["news"].all()
    }

    private static func older(_ json: JSON) -> [Old] {
        json["prev"].list.compactMap { p in
            guard let job = p["job"].ref, let title = p["title"].line else { return nil }
            return Old(id: job, title: title, at: p["at"].date)
        }
    }
}

extension API {
    /// 답할 것은 늘 와 있는 소식(`World.turns`)에서 센다. 이것은 그 아래에 놓일 것만 가져온다.
    public static let inbox = Query<Inbox>(get("/inbox"))
}
