import SwiftUI

/// 아래 탭의 화면 하나가 놓은 아래 막대. 화면들이 옆으로 옮겨 가는 동안은 앱의 틀이 똑같은 것을 제자리에 그린다.
/// 막대까지 함께 밀려 다니면 손이 갈 자리가 흔들린다.
@Observable public final class BarStand {
    /// 틀이 대신 그리는 동안 화면의 것은 비켜 있는다.
    public var isHeld = false
    /// 옮겨 가는 동안 막대를 눌렀다. 찾는 칸이 보고 글자판을 올린다.
    public var isAsked = false
    /// 막대의 모습과 그 바탕. 화면이 막대를 다시 그릴 때마다 새것으로 바뀐다.
    public fileprivate(set) var face: AnyView?
    @ObservationIgnored public fileprivate(set) var ground: Color?

    public init() {}
}

public extension EnvironmentValues {
    /// 앱의 틀이 아래 탭의 화면마다 하나씩 준다.
    @Entry var barStand: BarStand?
}

extension View {
    @ViewBuilder func handed(to stand: BarStand?, on ground: Color?) -> some View {
        if let stand { modifier(Handed(stand: stand, ground: ground, face: self)) } else { self }
    }
}

private struct Handed<Face: View>: ViewModifier {
    let stand: BarStand
    let ground: Color?
    let face: Face
    /// 화면에서 받던 것을 틀이 그리는 것도 그대로 받는다.
    @Environment(\.self) private var around

    func body(content: Content) -> some View {
        stand.ground = ground
        stand.face = AnyView(face.environment(\.barStand, nil).environment(\.self, around))
        return content.opacity(stand.isHeld ? 0 : 1)
    }
}
