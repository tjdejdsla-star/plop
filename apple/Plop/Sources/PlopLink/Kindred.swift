import Foundation
import Security

/// 같은 Apple 계정의 기기끼리만 보는 자리. 컴퓨터가 잇는 말을 놓아 두면 그 사람의 폰이 QR 없이 읽는다.
public protocol Kindred: Sendable {
    /// 놓여 있는 표. 읽을 수 없으면 비어 있다.
    func tickets() -> [Ticket]
}

/// iCloud 키체인. 애플도 풀지 못하게 잠겨 그 계정의 기기로만 오가고, 같은 팀이 서명한 plop 만 연다.
/// 계정이 없으면 이 기기에만 남고, 서명하지 않은 앱은 쓰지 못한다.
public struct KindredKeychain: Kindred {
    private let group: String
    private static let service = "plop.family"

    public init(group: String) { self.group = group }

    /// 앱의 Info.plist 의 `PlopFamily` 에 적힌 무리. 쓰지 못하는 앱(서명하지 않은 것)이면 nil.
    public static let plop: KindredKeychain? = {
        guard let group = Bundle.main.object(forInfoDictionaryKey: "PlopFamily") as? String, !group.isEmpty else { return nil }
        let family = KindredKeychain(group: group)
        return family.isOpen ? family : nil
    }()

    private var isOpen: Bool { [errSecSuccess, errSecItemNotFound, errSecInteractionNotAllowed].contains(SecItemCopyMatching(item() as CFDictionary, nil)) }

    private func item(_ room: String? = nil) -> [CFString: Any] {
        var q: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword, kSecAttrService: Self.service, kSecAttrAccessGroup: group,
            kSecAttrSynchronizable: true, kSecUseDataProtectionKeychain: true,
        ]
        q[kSecAttrAccount] = room
        return q
    }

    private func texts(_ room: String? = nil) -> [String] {
        var q = item(room)
        q[kSecMatchLimit] = kSecMatchLimitAll
        q[kSecReturnData] = true
        var found: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &found) == errSecSuccess else { return [] }
        return (found as? [Data] ?? []).map { String(decoding: $0, as: UTF8.self) }
    }

    public func tickets() -> [Ticket] {
        texts().compactMap { try? Ticket($0) }.sorted { ($0.name, $0.room) < ($1.name, $1.room) }
    }

    /// 이 컴퓨터의 방(room)에 말을 놓는다. nil 이면 거둔다. 같은 말이면 다시 적지 않는다(적을 때마다 모든 기기로 오간다).
    public func lay(_ code: String?, for room: String) throws(VaultTrouble) {
        let old = texts(room).first
        guard old != code else { return }
        let done: OSStatus
        if let code {
            let new: [CFString: Any] = [kSecValueData: Data(code.utf8), kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlock]
            done = old == nil ? SecItemAdd(item(room).merging(new) { $1 } as CFDictionary, nil) : SecItemUpdate(item(room) as CFDictionary, new as CFDictionary)
        } else {
            done = SecItemDelete(item(room) as CFDictionary)
        }
        if done != errSecSuccess { throw done == errSecInteractionNotAllowed ? .locked : .failed(done) }
    }
}
