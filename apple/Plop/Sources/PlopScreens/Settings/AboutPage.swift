import SwiftUI

/// 판과 라이선스.
struct AboutPage: View {
    var body: some View { Later("plop 에 대해") }
}

nonisolated extension SettingItem {
    static var about: [SettingItem] { [SettingItem(.about, say("plop 에 대해"), "")] }
}
