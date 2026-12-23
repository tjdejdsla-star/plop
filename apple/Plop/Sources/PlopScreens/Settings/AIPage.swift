import SwiftUI

/// 이어 둔 AI 와 누가 무엇을 맡는지.
struct AIPage: View {
    var body: some View { Later("AI") }
}

nonisolated extension SettingItem {
    static var ai: [SettingItem] { [SettingItem(.ai, say("AI"), "")] }
}
