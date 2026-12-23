import SwiftUI

/// AI 가 어디까지 스스로 하나.
struct PermissionPage: View {
    var body: some View { Later("권한") }
}

nonisolated extension SettingItem {
    static var permission: [SettingItem] { [SettingItem(.permission, say("권한"), "")] }
}
