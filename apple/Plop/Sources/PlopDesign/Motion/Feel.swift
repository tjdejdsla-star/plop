import SwiftUI

public extension View {
    /// 값이 바뀔 때 둥근 톡 한 번. 앱의 진동은 이것뿐이고 유리 단추에는 이미 들어 있다.
    func feel<T: Equatable>(_ trigger: T) -> some View {
        sensoryFeedback(.impact(flexibility: .soft, intensity: 0.45), trigger: trigger)
    }
}
