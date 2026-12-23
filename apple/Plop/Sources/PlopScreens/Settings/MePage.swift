import SwiftUI

/// 나에 대해 plop 이 아는 것.
struct MePage: View {
    var body: some View { Later("나") }
}

nonisolated extension SettingItem {
    static var me: [SettingItem] { [SettingItem(.me, say("나"), "")] }
}
