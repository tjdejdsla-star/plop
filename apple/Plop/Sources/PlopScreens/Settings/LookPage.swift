import SwiftUI

/// 밝기, 글자, 말, 소리.
struct LookPage: View {
    var body: some View { Later("화면 및 소리") }
}

nonisolated extension SettingItem {
    static var look: [SettingItem] { [SettingItem(.look, say("화면 및 소리"), "")] }
}
