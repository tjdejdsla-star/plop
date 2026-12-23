import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 무엇이 얼마나 쓰는지, 백업, 옛 plop 에서 가져오기.
struct StoragePage: View {
    var body: some View {
        SettingPage(say("저장 공간")) {
            #if os(macOS)
            VStack(alignment: .leading, spacing: Space.small) {
                SectionHead(say("옛 plop 에서 가져오기")).padding(.horizontal, Space.card)
                MovingCard()
            }
            .here("moving")
            #endif
        }
    }
}

nonisolated extension SettingItem {
    static var storage: [SettingItem] {
        [SettingItem(.storage, say("저장 공간"), "")]
    }
}
