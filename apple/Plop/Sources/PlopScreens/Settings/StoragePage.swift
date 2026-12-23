import SwiftUI

/// 무엇이 자리를 쓰나, 백업과 옮겨 오기.
struct StoragePage: View {
    var body: some View { Later("저장 공간") }
}

nonisolated extension SettingItem {
    static var storage: [SettingItem] { [SettingItem(.storage, say("저장 공간"), "")] }
}
