import Foundation

/// 결과를 기한이 있는 링크로 보낸 것. 받은 사람은 보기만 한다.
public struct Share: Readable, Identifiable {
    public let id: String
    public var job: Int?
    public var title: String?
    public var url: URL
    public var until: Date?
    /// 아직 열리는가.
    public var isLive: Bool

    public init?(_ json: JSON) {
        guard let id = json["id"].text, let url = json["url"].text.flatMap(Web.init)?.url else { return nil }
        self.id = id
        self.url = url
        job = json["job"].ref
        title = json["title"].line
        until = json["until"].date
        isLive = json["live"].bool ?? true
    }
}

extension API {
    /// 그 일의 결과를 링크로. 며칠 뒤에 저절로 닫힌다.
    public static func share(job: Int, days: Int) -> Query<Share> {
        Query(post("/share", ["job": .int(job), "days": .int(days)], patience: 40))
    }

    public static let shares = Query<[Share]>.list(get("/shares"), at: "items")
    public static func stop(share: String) -> Call { post("/share/\(share)/stop") }
}
