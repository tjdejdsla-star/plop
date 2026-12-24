import SwiftUI

public extension View {
    /// 고른 줄이나 칸이면 참. 바깥의 `dropSelection` 이 이 자리로 판을 옮긴다.
    func spot(_ chosen: Bool) -> some View {
        anchorPreference(key: SpotKey.self, value: .bounds) { chosen ? $0 : nil }
    }

    /// 고른 자리의 판이 물방울처럼 늘어났다 모이며 옮겨 간다. 줄을 담은 VStack 이나 LazyVStack 에 붙인다.
    /// isRaised 는 회색 자리 위에 떠 있는 판처럼 옅은 그늘을 둔다.
    func dropSelection(_ axis: Axis = .vertical, radius: CGFloat = Round.medium, tone: Color = Tone.chosen, isRaised: Bool = false) -> some View {
        environment(\.hasDrop, true)
            .backgroundPreferenceValue(SpotKey.self) { spot in
                GeometryReader { space in
                    DropBand(spot: spot.map { space[$0] }, axis: axis, radius: radius, tone: tone, isRaised: isRaised)
                }
            }
            // 안쪽의 고른 자리가 바깥 목록의 것으로 읽히지 않게 여기서 끊는다
            .transformPreference(SpotKey.self) { $0 = nil }
    }
}

extension EnvironmentValues {
    /// 판을 대신 그려 줄 곳이 바깥에 있는지. 없으면 줄이 제 판을 그린다.
    @Entry var hasDrop = false
}

nonisolated struct SpotKey: PreferenceKey {
    static var defaultValue: Anchor<CGRect>? { nil }
    static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) { value = value ?? nextValue() }
}

private struct DropBand: View {
    let spot: CGRect?
    let axis: Axis
    let radius: CGFloat
    let tone: Color
    let isRaised: Bool
    @State private var band = CGRect.zero
    @State private var forward = true
    @State private var shown = false
    @State private var moves = false

    var body: some View {
        BandShape(band: band, axis: axis, radius: radius)
            .fill(tone)
            .shadow(color: .black.opacity(isRaised ? 0.08 : 0), radius: 1.5, y: 1)
            .animation(moves ? Move.drop(forward: forward) : nil, value: band)
            .opacity(shown ? 1 : 0)
            .animation(Move.small, value: shown)
            .allowsHitTesting(false)
            .onChange(of: spot, initial: true) { _, new in follow(new) }
            .lively(spot)
    }

    private func follow(_ new: CGRect?) {
        guard let new else {
            shown = false
            return
        }
        moves = shown
        forward = axis == .vertical ? new.minY > band.minY : new.minX > band.minX
        band = new
        shown = true
    }
}

/// 옮겨 가는 방향의 두 끝만 움직이는 둥근 판.
private nonisolated struct BandShape: Shape {
    var band: CGRect
    let axis: Axis
    let radius: CGFloat

    var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { axis == .vertical ? AnimatablePair(band.minY, band.maxY) : AnimatablePair(band.minX, band.maxX) }
        set {
            let start = newValue.first, long = max(0, newValue.second - newValue.first)
            band = axis == .vertical
                ? CGRect(x: band.minX, y: start, width: band.width, height: long)
                : CGRect(x: start, y: band.minY, width: long, height: band.height)
        }
    }

    func path(in rect: CGRect) -> Path {
        Path(roundedRect: band, cornerRadius: min(radius, band.width / 2, band.height / 2), style: .continuous)
    }
}
