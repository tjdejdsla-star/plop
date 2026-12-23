import SwiftUI

/// 붙여 둔 도구와 바깥 서비스.
struct ToolsPage: View {
    var body: some View { Later("도구와 연결") }
}

nonisolated extension SettingItem {
    static var tools: [SettingItem] { [SettingItem(.tools, say("도구와 연결"), "")] }
}
