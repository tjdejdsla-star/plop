import SwiftUI

/// 새 판.
struct UpdatePage: View {
    var body: some View { Later("업데이트") }
}

nonisolated extension SettingItem {
    static var update: [SettingItem] { [SettingItem(.update, say("업데이트"), "")] }
}
