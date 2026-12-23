import Foundation

/// 폴더에 적혀 있는 명령 하나("package.json" 의 start 같은 것).
public struct Recipe: Readable, Identifiable {
    public let name: String
    public let command: String
    public var from: String?
    public var id: String { command }

    public init?(_ json: JSON) {
        guard let name = json["name"].text, let command = json["cmd"].text else { return nil }
        (self.name, self.command) = (name, command)
        from = json["from"].text
    }
}

extension API {
    public static func recipes(in folder: String) -> Query<[Recipe]> { .list(get("/term/scripts", ["where": folder]), at: "scripts") }
    /// 맡긴 일이 하면서 남긴 글.
    public static func output(job: Int, since: Int) -> Query<Output> {
        Query(get("/term/job/\(job)", ["since": String(since), "wait": "20"], patience: 35))
    }
}
