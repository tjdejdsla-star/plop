import SwiftUI

/// 본체가 도는 컴퓨터.
struct MacPage: View {
    var body: some View { Later("이 컴퓨터") }
}

nonisolated extension SettingItem {
    static var mac: [SettingItem] { [SettingItem(.mac, say("이 컴퓨터"), "")] }
}
