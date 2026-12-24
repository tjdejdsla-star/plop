import SwiftUI

/// Google 계정의 표시. 네 색이 도는 작은 점.
public struct GoogleDot: View {
    private static let colors = [
        Color(red: 0.26, green: 0.52, blue: 0.96), Color(red: 0.92, green: 0.26, blue: 0.21), Color(red: 0.98, green: 0.74, blue: 0.02),
        Color(red: 0.20, green: 0.66, blue: 0.33), Color(red: 0.26, green: 0.52, blue: 0.96),
    ]
    private let side: CGFloat

    public init(side: CGFloat = 10) { self.side = side }

    public var body: some View { Circle().fill(AngularGradient(colors: Self.colors, center: .center)).frame(width: side, height: side) }
}
