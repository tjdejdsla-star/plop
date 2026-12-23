import CryptoKit
import Foundation

/// 짝지은 컴퓨터 하나. 이 안의 열쇠는 열쇠고리에만 두고 화면과 기록에 내놓지 않는다.
public struct Computer: Sendable, Hashable, Identifiable, Codable {
    /// 컴퓨터의 공개 열쇠에서 나온 번호. 같은 컴퓨터는 다시 짝지어도 같다
    public let id: String
    public internal(set) var name: String
    /// "book-pro", "mini" 처럼 어떤 Mac 인지. 모르면 nil
    public internal(set) var family: String?
    public let added: Date

    /// 컴퓨터의 공개 열쇠
    let key: Data
    /// 이 컴퓨터에만 쓰는 폰의 비밀 열쇠. 컴퓨터마다 달라서 하나를 지워도 나머지는 그대로다
    let secret: Data
    /// 중계에서 만나는 방
    let room: String
    var relay: Relay
    /// 같은 Wi-Fi 에서 두드려 볼 주소. 마지막으로 들은 것
    var spots: [Spot]
    /// 잠긴 알림을 받는 자리. 켜지 않았으면 nil
    var mail: Mail?

    /// 표에 적힌 컴퓨터. 이미 짝지은 적이 있으면 그때의 열쇠를 이어 쓴다(컴퓨터에 같은 폰이 둘로 보이지 않게).
    init(_ ticket: Ticket, known: Computer? = nil, now: Date = .now) {
        id = Self.id(of: ticket.key)
        name = ticket.name
        family = ticket.family ?? known?.family
        added = known?.added ?? now
        key = ticket.key
        secret = known?.secret ?? Noise.Private().rawRepresentation
        room = ticket.room
        relay = ticket.relay
        spots = ticket.spots
        mail = known?.mail
    }

    static func id(of key: Data) -> String {
        String(Noise.digest("plop-computer/1", key).base64URL.prefix(16))
    }

    /// 컴퓨터가 이 폰을 부르는 번호. 기기 목록에서 이 폰을 찾을 때 쓴다.
    public var device: String {
        (try? Noise.Private(rawRepresentation: secret)).map { Noise.device($0.publicKey) } ?? ""
    }

    /// 인사할 때 들은 새 소식을 적는다. 달라진 것이 있으면 true.
    mutating func learn(_ hello: Hello) -> Bool {
        let was = self
        let name = hello.mac.tidy()
        if !name.isEmpty { self.name = name }
        if let family = hello.family?.tidy(20), !family.isEmpty { self.family = family }
        // 중계를 옮겨도 다시 짝짓지 않는다
        if let relay = hello.relay.flatMap(Relay.init) { self.relay = relay }
        let spots = Spot.all(hello.lan)
        if !spots.isEmpty { self.spots = spots }
        return self != was
    }
}

/// 잠긴 알림을 받는 자리. 중계가 준 번호와, 이 폰과 컴퓨터만 아는 봉투 열쇠.
struct Mail: Sendable, Hashable, Codable {
    var id: String
    /// 중계에 내 번호임을 보이는 글
    var secret: String
    var relay: Relay
    /// 봉투 열쇠
    var key: Data
    /// 중계에 알려 둔 기기 번호와 환경
    var token: Data
    var sandbox: Bool
}

// 기록이나 화면에 찍어도 열쇠가 나오지 않게 한다.
extension Computer: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    public var description: String { "Computer(\(name))" }
    public var debugDescription: String { description }
    public var customMirror: Mirror { Mirror(self, children: ["id": id, "name": name]) }
}

extension Mail: CustomStringConvertible, CustomReflectable {
    var description: String { "Mail" }
    var customMirror: Mirror { Mirror(self, children: [:]) }
}

/// 컴퓨터에 알려 줄 이 폰의 이름과 판.
public struct Phone: Sendable, Hashable {
    public var name: String
    public var app: String
    public var language: String

    public init(name: String, app: String, language: String = Locale.preferredLanguages.first ?? "ko") {
        (self.name, self.app, self.language) = (name, app, language)
    }

    func greeting(_ word: String?) -> Greeting {
        Greeting(name: name.tidy(), kind: "ios", app: app.tidy(20), lang: language.tidy(12), pair: word)
    }
}
