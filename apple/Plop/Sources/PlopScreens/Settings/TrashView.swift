import SwiftUI

/// 지운 것과 되살리기.
public struct TrashView: View {
    public init() {}

    public var body: some View { SettingsFrame(.trash) { Later("최근 삭제된 항목") } }
}

nonisolated extension SettingItem {
    static var trash: [SettingItem] { [SettingItem(.trash, say("최근 삭제된 항목"), "")] }
}
