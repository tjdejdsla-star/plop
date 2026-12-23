import SwiftUI

public extension View {
    /// 고른 줄이나 칸이면 참. 바깥의 `dropSelection` 이 이 자리로 판을 옮긴다.
    func spot(_ chosen: Bool) -> some View {
        anchorPreference(key: SpotKey.self, value: .bounds) { chosen ? $0 : nil }
    }

    /// 고른 자리의 판이 물방울처럼 늘어났다 모이며 옮겨 간다. 줄을 담은 VStack 이나 LazyVStack 에 붙인다.
    func dropSelection(_ axis: Axis = .vertical, radius: CGFloat = Round.medium) -> some View {
        environment(\.hasDrop, true)
            .backgroundPreferenceValue(SpotKey.self) { spot in
                GeometryReader { space in
                    DropBand(spot: spot.map { space[$0] }, axis: axis, radius: radius)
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
    @State private var band = CGRect.zero
    @State private var forward = true
    @State private var shown = false
    @State private var moves = false

    /// 담은 곳의 길이가 바뀌어도 판이 흔들리지 않게, 끝을 언제나 같은 먼 곳에서 잰다.
    private let far: CGFloat = 100_000

    var body: some View {
        RoundedRectangle(cornerRadius: radius, style: .continuous)
            .fill(Tone.chosen)
            .animation(moves ? (forward ? Move.trail : Move.lead) : nil) { $0.padding(leading, start) }
            .animation(moves ? (forward ? Move.lead : Move.trail) : nil) { $0.padding(trailing, far - end) }
            .frame(
                width: axis == .vertical ? band.width : far,
                height: axis == .vertical ? far : band.height
            )
            .offset(x: axis == .vertical ? band.minX : 0, y: axis == .vertical ? 0 : band.minY)
            .opacity(shown ? 1 : 0)
            .animation(Move.small, value: shown)
            .allowsHitTesting(false)
            .onChange(of: spot, initial: true) { _, new in follow(new) }
            .lively(spot)
    }

    private var leading: Edge.Set { axis == .vertical ? .top : .leading }
    private var trailing: Edge.Set { axis == .vertical ? .bottom : .trailing }
    private var start: CGFloat { axis == .vertical ? band.minY : band.minX }
    private var end: CGFloat { axis == .vertical ? band.maxY : band.maxX }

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
