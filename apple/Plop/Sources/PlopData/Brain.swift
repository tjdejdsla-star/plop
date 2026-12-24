import Foundation

/// plop 의 AI 를 빌려 쓰는 다른 프로그램 하나와, 오늘 얼마나 썼는지.
public struct Brain: Readable, Identifiable {
    public let id: String
    public var name: String
    public var calls: Int
    public var fails: Int
    /// 한 번에 걸리는 시간.
    public var pace: Double?
    public var last: Date?
    public var ai: AI?

    /// 한 번이라도 쓴 적이 있다.
    public var isUsed: Bool { calls > 0 || last != nil }

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        id = json["who"].text ?? ""
        // 프로그램이 스스로 적은 이름이라 빈칸 대신 줄이나 밑줄이 들어 있다
        name = id.replacing("_", with: " ").replacing("-", with: " ").trimmingCharacters(in: .whitespaces)
        calls = json["calls"].int ?? 0
        fails = json["fails"].int ?? 0
        pace = json["sec"].double
        last = json["last"].date
        ai = AI(engine: json["engine"].text)
    }
}

extension API {
    public static let brains = Query<[Brain]>.list(get("/addons"), at: "brains")
}
