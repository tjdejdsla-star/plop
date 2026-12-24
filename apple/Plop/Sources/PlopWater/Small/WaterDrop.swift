import Metal
import SwiftUI

/// 작은 물방울 하나. 목록의 줄과 표시에 쓴다. 큰 물방울과 같은 붓으로 한 번만 그려 두고 나눠 쓴다.
public struct WaterDrop: View {
    @Environment(\.dropPrints) private var prints
    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var scale
    private let radius: Double

    /// size 는 물방울이 놓이는 네모의 한 변.
    public init(size: Double) { radius = size * 0.42 }
    public init(radius: Double) { self.radius = radius }

    public var body: some View {
        Color.clear.frame(width: radius / 0.42, height: radius / 0.42).overlay {
            if let image = prints.image(radius: radius, isDark: scheme == .dark, scale: scale) { Image(decorative: image, scale: scale).fixedSize() }
        }
        .accessibilityHidden(true)
    }
}

/// 크기마다 한 장씩 그려 둔 작은 물방울.
final class DropPrints {
    private struct Kind: Hashable { let radius: Double, isDark: Bool, scale: Double }
    private var made: [Kind: CGImage] = [:]
    private lazy var renderer = WaterRenderer()

    func image(radius: Double, isDark: Bool, scale: Double) -> CGImage? {
        let kind = Kind(radius: (radius * 4).rounded() / 4, isDark: isDark, scale: scale)
        if let image = made[kind] { return image }
        let side = ((kind.radius * 4.4 + 8) * scale).rounded(.up) / scale
        var scene = WaterScene(size: Point(side, side), pixels: scale, isDark: isDark)
        scene.add(.zero, radius: 0, join: 1)   // 첫 자리는 큰 물방울의 것이라 비워 둔다.
        scene.add(Point(side, side) / 2, radius: kind.radius, join: (0.55 * kind.radius).held(1.2, 15))
        let image = renderer?.picture(of: scene)
        made[kind] = image
        return image
    }
}

private struct DropPrintsKey: @MainActor EnvironmentKey { static let defaultValue = DropPrints() }
extension EnvironmentValues {
    @MainActor var dropPrints: DropPrints { get { self[DropPrintsKey.self] } set { self[DropPrintsKey.self] = newValue } }
}
