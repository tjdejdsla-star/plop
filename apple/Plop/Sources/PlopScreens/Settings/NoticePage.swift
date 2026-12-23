import SwiftUI

/// 무엇을 언제 알리나.
struct NoticePage: View {
    var body: some View { Later("알림") }
}

nonisolated extension SettingItem {
    static var notice: [SettingItem] { [SettingItem(.notice, say("알림"), "")] }
}
