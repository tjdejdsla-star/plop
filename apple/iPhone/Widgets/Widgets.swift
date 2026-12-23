import AppIntents
import PlopGlance
import SwiftUI
import WidgetKit

/// 홈 화면, 잠금 화면, 제어 센터, 실시간 현황. 모양은 모두 PlopGlance 에 있다.
@main struct Widgets: WidgetBundle {
    var body: some Widget {
        NowWidget()
        TurnWidget()
        MadeWidget()
        DropWidget()
        WriteControl()
        DoingWidget()
    }
}

struct WidgetIntents: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] { [GlanceIntents.self] }
}
