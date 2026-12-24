#if os(iOS)
import PlopDesign
import SwiftUI

/// 이어 둔 컴퓨터가 없을 때의 화면.
///
///     StartView { tour = … }      // "Mac 없이 둘러보기"를 눌렀을 때
public struct StartView: View {
    private let tour: () -> Void
    @Environment(Pairer.self) private var pairer

    public init(tour: @escaping () -> Void) { self.tour = tour }

    public var body: some View { PairFlow(pairer: pairer, tour: tour) }
}
#endif
