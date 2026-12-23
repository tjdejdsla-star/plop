import SwiftUI

/// 얼마나 썼고 얼마나 남았나.
struct UsagePage: View {
    var body: some View { Later("사용량") }
}

nonisolated extension SettingItem {
    static var usage: [SettingItem] { [SettingItem(.usage, say("사용량"), "")] }
}
