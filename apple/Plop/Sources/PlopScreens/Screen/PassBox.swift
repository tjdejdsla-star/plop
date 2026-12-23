import Foundation
import LocalAuthentication
import Security

extension Far {
    /// Mac 의 이름과 암호를 이 아이폰의 열쇠고리에만 둔다. 꺼낼 때마다 Face ID 로 본인인지 보고, 다른 기기로 옮겨 가지 않는다.
    /// 기기에 암호가 걸려 있지 않으면 아예 남기지 않는다.
    nonisolated enum PassBox {
        private struct Kept: Codable { let user: String, password: String }

        private static func query(_ computer: String) -> [CFString: Any] {
            [kSecClass: kSecClassGenericPassword, kSecAttrService: "plop.screen", kSecAttrAccount: computer, kSecUseDataProtectionKeychain: true]
        }

        /// 묻지 않고, 남겨 둔 것이 있는지만.
        static func has(_ computer: String) -> Bool {
            let quiet = LAContext()
            quiet.interactionNotAllowed = true
            let ask = query(computer).merging([kSecUseAuthenticationContext: quiet, kSecReturnAttributes: true]) { $1 }
            let said = SecItemCopyMatching(ask as CFDictionary, nil)
            return said == errSecSuccess || said == errSecInteractionNotAllowed
        }

        @concurrent static func open(_ computer: String, why: String) async -> Login? {
            let face = LAContext()
            face.localizedReason = why
            let ask = query(computer).merging([kSecUseAuthenticationContext: face, kSecReturnData: true]) { $1 }
            var found: CFTypeRef?
            guard SecItemCopyMatching(ask as CFDictionary, &found) == errSecSuccess, let data = found as? Data,
                let kept = try? JSONDecoder().decode(Kept.self, from: data)
            else { return nil }
            return Login(user: kept.user, password: kept.password)
        }

        @discardableResult
        @concurrent static func keep(_ login: Login, for computer: String) async -> Bool {
            forget(computer)
            guard let data = try? JSONEncoder().encode(Kept(user: login.user, password: login.password)),
                let guarding = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .userPresence, nil)
            else { return false }
            let new = query(computer).merging([kSecAttrAccessControl: guarding, kSecValueData: data]) { $1 }
            return SecItemAdd(new as CFDictionary, nil) == errSecSuccess
        }

        static func forget(_ computer: String) { SecItemDelete(query(computer) as CFDictionary) }
    }
}
