import SwiftUI

/// 이 Mac 의 앱과 본체를 만지는 손. Mac 의 틀이 준다: `.environment(\.macHand, MacHand(restart: { await core.restart() }))`
/// 주지 않은 것은 화면에 나오지 않는다. 폰과 미리보기에는 없다.
public struct MacHand {
    /// 본체를 껐다 켠다. 다시 답하면 참.
    public var restart: (() async -> Bool)?

    public init(restart: (() async -> Bool)? = nil) { self.restart = restart }
}

public extension EnvironmentValues {
    @Entry var macHand = MacHand()
}
