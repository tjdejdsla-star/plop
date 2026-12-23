import SwiftUI

/// 맡겨 둔 열쇠.
struct KeysPage: View {
    var body: some View { Later("키 보관소") }
}

nonisolated extension SettingItem {
    static var keys: [SettingItem] { [SettingItem(.keys, say("키 보관소"), "")] }
}
