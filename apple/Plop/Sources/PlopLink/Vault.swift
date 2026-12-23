import Foundation
import Security

/// 짝지은 컴퓨터를 두는 곳. 여럿을 둘 수 있다.
public protocol Vault: Sendable {
    /// 먼저 짝지은 것부터.
    func all() throws -> [Computer]
    /// 있으면 바꾸고 없으면 더한다.
    func save(_ computer: Computer) throws
    func remove(_ id: Computer.ID) throws
}

extension Vault {
    public func computer(_ id: Computer.ID) throws -> Computer? {
        try all().first { $0.id == id }
    }

    /// 그사이 다른 곳(알림 확장, 앱)이 적은 것을 덮지 않게 새로 읽어 그 칸만 고친다. 지운 컴퓨터는 되살리지 않는다.
    @discardableResult
    func change(_ id: Computer.ID, _ edit: (inout Computer) -> Void) throws -> Computer? {
        guard var computer = try computer(id) else { return nil }
        let was = computer
        edit(&computer)
        if computer != was { try save(computer) }
        return computer
    }
}

/// 열쇠고리를 쓰지 못한 까닭.
public enum VaultTrouble: Error, Sendable, Hashable {
    /// 폰을 켜고 아직 한 번도 잠금을 풀지 않았다. 짝이 없는 것이 아니다
    case locked
    case failed(OSStatus)
}

/// 이 기기의 열쇠고리. 백업과 다른 기기로 옮겨 가지 않고, 폰을 켠 뒤 한 번 풀면 뒤에서도 읽는다(잠긴 알림을 열어야 해서).
///
/// 무리(access group)를 적지 않으면 앱의 `keychain-access-groups` 첫 칸에 둔다. 앱과 확장의 첫 칸이 같으면 함께 쓴다.
public struct Keychain: Vault {
    private let service: String
    private let group: String?

    public init(service: String = "plop.computers", group: String? = nil) {
        (self.service, self.group) = (service, group)
    }

    private func item(_ id: String? = nil) -> [CFString: Any] {
        var q: [CFString: Any] = [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecUseDataProtectionKeychain: true]
        q[kSecAttrAccount] = id
        q[kSecAttrAccessGroup] = group
        return q
    }

    private func check(_ code: OSStatus) throws {
        switch code {
        case errSecSuccess: return
        case errSecInteractionNotAllowed: throw VaultTrouble.locked
        default: throw VaultTrouble.failed(code)
        }
    }

    public func all() throws -> [Computer] {
        var q = item()
        q[kSecMatchLimit] = kSecMatchLimitAll
        q[kSecReturnData] = true
        var found: CFTypeRef?
        let code = SecItemCopyMatching(q as CFDictionary, &found)
        if code == errSecItemNotFound { return [] }
        try check(code)
        // 읽지 못하는 것 하나 때문에 나머지까지 잃지 않는다
        let all = (found as? [Data] ?? []).compactMap { try? JSONDecoder().decode(Computer.self, from: $0) }
        return all.sorted { $0.added < $1.added }
    }

    public func save(_ computer: Computer) throws {
        let new: [CFString: Any] = [
            kSecValueData: try JSONEncoder().encode(computer),
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        let code = SecItemUpdate(item(computer.id) as CFDictionary, new as CFDictionary)
        guard code == errSecItemNotFound else { return try check(code) }
        try check(SecItemAdd(item(computer.id).merging(new) { $1 } as CFDictionary, nil))
    }

    public func remove(_ id: Computer.ID) throws {
        let code = SecItemDelete(item(id) as CFDictionary)
        if code != errSecItemNotFound { try check(code) }
    }
}
