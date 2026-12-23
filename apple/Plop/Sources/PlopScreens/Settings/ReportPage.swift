import SwiftUI

/// 고장 난 것과 알리기.
struct ReportPage: View {
    var body: some View { Later("문제 알리기") }
}

nonisolated extension SettingItem {
    static var report: [SettingItem] { [SettingItem(.report, say("문제 알리기"), "")] }
}
