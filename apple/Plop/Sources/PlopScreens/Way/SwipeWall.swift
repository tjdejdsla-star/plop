import SwiftUI

public extension View {
    /// 이 자리에서 시작한 손짓은 화면을 옆으로 밀지 않는다. 물방울처럼 스스로 끌리는 것에 붙인다.
    func holdsSwipe() -> some View {
        #if os(iOS)
        background { SwipeWall() }
        #else
        self
        #endif
    }
}

#if os(iOS)
/// 손짓을 붙드는 자리의 표시. 화면을 미는 쪽이 손가락 밑에 이것이 있는지 본다.
public struct SwipeWall: UIViewRepresentable {
    public final class Wall: UIView {}

    public func makeUIView(context: Context) -> Wall { Wall() }
    public func updateUIView(_ wall: Wall, context: Context) {}
}
#endif
