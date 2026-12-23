import CryptoKit
import Foundation
import PlopData

/// 잠긴 알림을 연다. 글은 컴퓨터가 잠갔고 이 폰만 풀 수 있어서, 중계와 Apple 은 무슨 알림인지 모른다.
///
///     let note = Sealed.open(request.content.userInfo, with: Keychain())
///     content.title = note.title; content.body = note.body; content.userInfo = note.userInfo
///
/// 봉투 밖에 적힌 것은 누가 적었는지 알 수 없다. 화면을 옮기는 데 쓰는 값도 여기서 준 것만 쓴다.
public enum Sealed {
    public struct Note: Sendable, Hashable {
        /// 이 알림을 보낸 컴퓨터. 봉투를 열지 못했으면 nil
        public var computer: Computer.ID?
        public var title: String
        public var body: String
        /// 알림에 붙일 단추의 종류
        public var category: String?
        public var sound: String?
        /// 누르면 어디로 갈지 같은, 봉투 안의 나머지 값
        public var data: [String: JSON]

        /// `UNNotificationContent.userInfo` 에 넣을 것. 어느 컴퓨터의 알림인지 `computer` 로 적혀 있다.
        public var userInfo: [String: any Sendable] {
            var all = data.compactMapValues(\.plain)
            all["computer"] = computer
            return all
        }
    }

    /// 열지 못했을 때 보일 글. 폰을 켜고 잠금을 풀기 전이거나 열쇠가 바뀐 때다.
    public static var fallback: Note {
        Note(title: "plop", body: String(localized: "새 소식이 있어요"), data: [:])
    }

    /// 짝지은 컴퓨터의 열쇠를 차례로 맞춰 본다. 언제나 보일 글을 돌려준다.
    public static func open(_ userInfo: [AnyHashable: Any], with vault: any Vault) -> Note {
        guard let text = userInfo["e"] as? String, let sealed = Data(base64URL: text) else { return fallback }
        for computer in (try? vault.all()) ?? [] {
            guard let key = computer.mail?.key, let note = open(sealed, key) else { continue }
            var mine = note
            mine.computer = computer.id
            return mine
        }
        return fallback
    }

    static func open(_ sealed: Data, _ key: Data) -> Note? {
        guard let box = try? ChaChaPoly.SealedBox(combined: sealed),
            let plain = try? ChaChaPoly.open(box, using: SymmetricKey(data: key), authenticating: Data("plop-push/1".utf8)),
            let letter = try? JSONDecoder().decode(Letter.self, from: plain)
        else { return nil }
        let data = letter.data?.mapValues(\.json) ?? [:]
        let title = letter.title?.tidy(200) ?? ""
        return Note(
            title: title.isEmpty ? fallback.title : title, body: letter.body ?? fallback.body,
            category: data["category"]?.text, sound: data["sound"]?.text, data: data)
    }
}

/// 봉투 안의 글.
private struct Letter: Decodable {
    var title: String?
    var body: String?
    var data: [String: Loose]?
}

/// 무엇이 올지 모르는 값 하나.
private struct Loose: Decodable {
    let json: JSON

    init(from decoder: any Decoder) throws {
        let c = try decoder.singleValueContainer()
        json =
            if c.decodeNil() { .null }
            else if let v = try? c.decode(Bool.self) { .bool(v) }
            else if let v = try? c.decode(Int.self) { .int(v) }
            else if let v = try? c.decode(Double.self) { .double(v) }
            else if let v = try? c.decode(String.self) { .string(v) }
            else if let v = try? c.decode([Loose].self) { .array(v.map(\.json)) }
            else { .object(try c.decode([String: Loose].self).mapValues(\.json)) }
    }
}

extension JSON {
    /// 알림에 붙일 수 있는 꼴. 빈 값은 붙일 수 없어 뺀다.
    fileprivate var plain: (any Sendable)? {
        switch self {
        case .null: nil
        case .bool(let v): v
        case .int(let v): v
        case .double(let v): v
        case .string(let v): v
        case .array(let v): v.compactMap(\.plain)
        case .object(let v): v.compactMapValues(\.plain)
        }
    }
}
