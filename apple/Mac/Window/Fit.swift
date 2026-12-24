import PlopDesign
import SwiftUI

/// 창의 너비에 무엇을 나란히 놓고 저마다 얼마를 줄지. 모자라면 목록부터 숨기고, 더 모자라면 살펴보기가 하던 일을 덮는다.
struct Fit: Equatable {
    static let gap = DeskGrip.gap
    /// 칸들의 오른쪽, 창의 끝까지.
    static let edge: CGFloat = 9
    /// 이보다 좁으면 목록과 살펴보기 가운데 하나만 편다.
    static let narrow: CGFloat = 1120
    /// 이보다 좁으면 살펴보기를 나란히 놓을 수 없다.
    static let tight: CGFloat = 854
    static let usualList: CGFloat = 280, usualShare = 0.5
    /// 살펴보기가 없어도 이만큼은 있어야 목록을 함께 둔다.
    private static let listLeast: CGFloat = 935

    let hasList: Bool
    let hasMain: Bool
    let hasSide: Bool
    let list: CGFloat
    let main: CGFloat
    let side: CGFloat
    /// 목록을 뺀 자리. 살펴보기는 이것의 몫(share)으로 기억한다.
    let room: CGFloat

    /// list 와 share 는 끌어서 정한 너비.
    init(_ studio: Studio, list saved: CGFloat = Self.usualList, share: Double = Self.usualShare) {
        let width = studio.width, isTight = width < Self.tight, scene = studio.scene, aside = studio.aside
        let hasStack = !aside.look(studio.thread).stack.isEmpty
        let isWanted = isTight ? aside.isOver : studio.isAtDesk ? aside.isOn : hasStack
        hasSide = (studio.thread != nil || studio.room != nil || hasStack) && !studio.isQuiet && !studio.isListFirst && isWanted
        hasMain = !hasSide || !isTight
        if scene.list == nil {
            hasList = false
        } else if studio.isAtDesk || hasSide {
            hasList = !studio.isQuiet && (width < Self.narrow ? studio.isListFirst || width >= Self.listLeast && !hasSide && studio.isListOn : studio.isListOn)
        } else {
            hasList = scene.main == nil || width >= Extent.rail + 224 + 470
        }
        let rail = studio.isSolo ? Self.gap : Extent.rail
        let most = width - rail - (hasSide ? 798 : 470)
        list = min(410, max(224, min(saved, most)))
        room = max(300, width - rail - (hasList ? list + Self.gap : 0) - Self.edge)
        side = !hasSide ? 0 : hasMain ? max(330, min(room * share, room - 445)) : room
        main = hasMain ? room - (hasSide ? side + Self.gap : 0) : 0
    }
}
