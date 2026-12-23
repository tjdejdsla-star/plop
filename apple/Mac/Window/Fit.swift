import PlopDesign
import SwiftUI

/// 창의 너비에 무엇을 나란히 놓을지. 모자라면 목록부터 숨기고, 그래도 모자라면 살펴보기가 하던 일을 덮는다.
struct Fit: Equatable {
    static let gap: CGFloat = 7
    private static let main: CGFloat = 420, side: CGFloat = 320
    /// 이보다 넓어야 살펴보기가 스스로 열린다.
    static let wide: CGFloat = 1120

    let hasList: Bool
    let hasMain: Bool
    let hasSide: Bool
    /// 자리가 모자라 숨은 목록이 있다.
    let isTight: Bool
    /// 목록, 하던 일, 살펴보기가 나눠 쓸 너비.
    let room: CGFloat
    private let listMin: CGFloat

    init(_ studio: Studio, side: Bool) {
        let scene = studio.scene
        room = max(320, studio.width - (studio.isSolo ? Self.gap : Extent.rail) - Self.gap)
        listMin = scene.list == .turns ? 300 : 224
        guard scene.main != nil else {
            (hasList, hasMain, hasSide, isTight) = (true, false, false, false)
            return
        }
        hasSide = side
        hasMain = !side || room >= Self.main + Self.side
        let taken = (hasMain ? Self.main : 0) + (side ? Self.side : 0)
        let fits = room >= listMin + taken
        hasList = scene.list != nil && studio.isListOn && fits
        isTight = scene.list != nil && !fits
    }

    /// 끌어서 넓힐 수 있는 만큼. 하던 일의 자리는 늘 남긴다.
    var list: ClosedRange<CGFloat> {
        listMin...max(listMin, min(listMin + 190, room - (hasMain ? Self.main : 0) - (hasSide ? Self.side : 0)))
    }

    func side(beside list: CGFloat) -> ClosedRange<CGFloat> {
        let used = hasList ? min(max(list, self.list.lowerBound), self.list.upperBound) : 0
        return Self.side...max(Self.side, min(900, room - used - Self.main))
    }
}
