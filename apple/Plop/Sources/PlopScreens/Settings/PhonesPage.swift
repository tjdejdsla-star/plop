import SwiftUI

/// 이어 둔 기기.
struct PhonesPage: View {
    var body: some View { Later("기기") }
}

nonisolated extension SettingItem {
    static var phones: [SettingItem] { [SettingItem(.phones, say("기기"), "")] }
}
