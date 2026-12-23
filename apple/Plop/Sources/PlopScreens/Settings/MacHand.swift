import SwiftUI

/// 이 Mac 의 앱과 본체를 만지는 손. Mac 의 틀이 준다: `.environment(\.macHand, MacHand(restart: { await core.restart() }))`
/// 주지 않은 것은 화면에 나오지 않는다. 폰과 미리보기에는 없다.
public struct MacHand {
    /// 켜고 끄는 것 하나. 설정의 "이 Mac" 에 받은 차례대로 놓인다.
    ///
    ///     .init("island", say("노치"), say("하는 일을 노치 둘레에 보여요"), $isIslandOn)
    public struct Switch: Identifiable {
        public let id: String
        let title: String
        let about: String?
        let isOn: Binding<Bool>

        public init(_ id: String, _ title: String, _ about: String? = nil, _ isOn: Binding<Bool>) {
            (self.id, self.title, self.about, self.isOn) = (id, title, about, isOn)
        }
    }

    /// 본체를 껐다 켠다. 다시 답하면 참.
    public var restart: (() async -> Bool)?
    /// 로그인할 때 열기, 메뉴 막대, 노치, 한 줄 창.
    public var switches: [Switch]

    public init(restart: (() async -> Bool)? = nil, switches: [Switch] = []) {
        self.restart = restart
        self.switches = switches
    }
}

public extension EnvironmentValues {
    @Entry var macHand = MacHand()
}
