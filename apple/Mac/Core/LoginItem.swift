import PlopDesign
import PlopScreens
import ServiceManagement
import SwiftUI

/// 로그인하면 plop 도 함께 켠다. 본체는 따로 켜지지만, 메뉴 막대와 이 Mac 의 알림은 앱이 떠 있어야 나온다.
enum LoginItem {
    static var isOn: Bool { SMAppService.mainApp.status == .enabled }

    static func turn(on: Bool) throws { if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() } }

    /// 설정의 "이 컴퓨터" 에 놓이는 스위치.
    static var knob: MacHand.Switch {
        .init("login", say("로그인할 때 열기"), say("Mac 을 켜면 메뉴 막대에 바로 있어요. 꺼도 맡긴 일은 이어져요"), Binding { isOn } set: { try? turn(on: $0) })
    }
}
