import SwiftUI

/// 대화 속의 것을 펼치거나 접는다. 맨 아래를 보고 있으면 스크롤이 아래 끝을 붙들어 누른 줄이 위로 밀려나는데, 그동안만 위를 붙들게 한다.
///
///     @Environment(\.unfold) private var unfold
///     Button { unfold { isOpen.toggle() } } label: { … }
public struct Unfold {
    private let hold: (() -> Void)?

    init(hold: (() -> Void)? = nil) { self.hold = hold }

    public func callAsFunction(_ change: @escaping () -> Void) {
        guard let hold else { return withAnimation(Move.small, change) }
        hold()
        // 어디를 붙들지가 스크롤에 적힌 다음에 펼친다
        Task { withAnimation(Move.small, change) }
    }
}

public extension EnvironmentValues {
    @Entry var unfold = Unfold()
}
