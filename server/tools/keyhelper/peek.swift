// 시험용: "다른 프로그램"이 plop 키를 창 없이 꺼내 보려는 흉내. 꺼내지면 0, 막히면 1 로 끝낸다.
import Foundation
import Security
SecKeychainSetUserInteractionAllowed(false)
let name = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "x"
let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "plop.keybox",
                        kSecAttrAccount as String: name, kSecReturnData as String: true, kSecMatchLimit as String: kSecMatchLimitOne]
var out: CFTypeRef?
let st = SecItemCopyMatching(q as CFDictionary, &out)
print("status \(st)")
exit(st == errSecSuccess ? 0 : 1)
