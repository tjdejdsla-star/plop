import Foundation

/// 컴퓨터가 보여 주는 QR 의 짝 표(plop://pair#…). 카메라로 읽었든, 링크로 열었든, 붙여 넣었든 똑같이 읽는다.
///
/// 표는 10분 동안 한 번만 쓸 수 있다. 지났는지는 컴퓨터만 알아서, 이을 때 `Trouble.expired` 로 알게 된다.
public struct Ticket: Sendable, Hashable {
    /// 표로 읽을 수 없는 까닭.
    public enum Wrong: Error, Sendable, Hashable, CaseIterable {
        /// plop 의 표가 아니다
        case notPlop
        /// 잘렸거나 칸이 망가졌다
        case torn
        /// 이 앱이 모르는 더 새로운 표다
        case newer

        /// 화면에 그대로 보여도 되는 말.
        public var say: String {
            switch self {
            case .notPlop: String(localized: "plop 의 QR 이 아니에요. 컴퓨터의 plop 에서 기기 연결을 열어 주세요.")
            case .torn: String(localized: "주소가 잘렸어요. QR 을 다시 찍거나 링크를 끝까지 복사해 주세요.")
            case .newer: String(localized: "이 앱이 모르는 새 QR 이에요. 앱을 업데이트해 주세요.")
            }
        }
    }

    /// 이으려는 컴퓨터의 이름. 잇기 전에 맞는지 보여 준다.
    public let name: String
    /// "book-pro", "mini" 처럼 어떤 Mac 인지. 모르면 nil
    public let family: String?

    /// 짝지은 뒤 그 컴퓨터의 `Computer.id`.
    public var computer: Computer.ID { Computer.id(of: key) }

    let key: Data
    let room: String
    let word: String
    let relay: Relay
    let spots: [Spot]

    /// 글 속에 섞여 있어도 표만 골라 읽는다.
    public init(_ text: String) throws(Wrong) {
        // 메신저를 거치면 # 이 %23 으로 바뀌어 온다. 나란히 깔린 판은 plop-next 처럼 앞말이 다르다
        let mark = "plop[a-z0-9.+-]*://pair/?(#|%23)"
        guard text.utf8.count <= 8192, let start = text.range(of: mark, options: [.caseInsensitive, .regularExpression]) else {
            throw .notPlop
        }
        var parts: [Substring: Substring] = [:]
        for part in text[start.upperBound...].prefix(while: { !$0.isWhitespace }).split(separator: "&") {
            guard let equal = part.firstIndex(of: "=") else { continue }
            let name = part[..<equal]
            if parts[name] == nil { parts[name] = part[part.index(after: equal)...] }
        }
        guard let version = parts["v"].flatMap({ Int($0) }) else { throw .torn }
        guard version == 1 else { throw version > 1 ? .newer : .torn }

        guard let key = parts["k"].flatMap({ Data(base64URL: $0) }), key.count == 32,
            let room = parts["r"], room.utf8.count == 26, room.utf8.allSatisfy({ (97...122).contains($0) || (50...55).contains($0) }),
            let word = parts["t"], (16...64).contains(word.utf8.count), Data(base64URL: word) != nil,
            let relay = parts["u"].flatMap({ $0.removingPercentEncoding }).flatMap(Relay.init)
        else { throw .torn }

        (self.key, self.room, self.word, self.relay) = (key, String(room), String(word), relay)
        let name = (parts["n"]?.removingPercentEncoding ?? "").tidy()
        self.name = name.isEmpty ? String(localized: "내 컴퓨터") : name
        family = parts["m"].map { String($0).tidy(20) }
        spots = Spot.all((parts["l"] ?? "").removingPercentEncoding?.split(separator: ",") ?? [])
    }

    /// 앱을 연 링크(`onOpenURL`).
    public init(_ url: URL) throws(Wrong) {
        try self.init(url.absoluteString)
    }
}
