import SwiftUI

/// 쓰는 법과 단축키.
public struct HelpView: View {
    public init() {}

    public var body: some View { SettingsFrame(.help) { Later("도움말") } }
}

nonisolated extension SettingItem {
    static var help: [SettingItem] { [SettingItem(.help, say("도움말"), "")] }
}
