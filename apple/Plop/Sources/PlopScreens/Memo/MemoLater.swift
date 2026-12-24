import PlopStore
import SwiftUI

extension View {
    /// 메모의 메뉴에서 "날짜 고르기"를 골랐을 때의 창. 메뉴 안에 보일 프로젝트들도 미리 챙겨 둔다.
    func memoLater(_ memo: Int, _ hand: Hand) -> some View { modifier(MemoLater(memo: memo, hand: hand)) }
}

private struct MemoLater: ViewModifier {
    let memo: Int
    let hand: Hand
    @Environment(Plop.self) private var plop

    func body(content: Content) -> some View {
        content
            // 줄마다 늘 달아 두면 목록이 무겁다. 고른 줄에만 붙였다가 닫히면 뗀다
            .background { if hand.deed(on: memo) == .later { MemoDay(close: hand.drop) { plop.remind(memo: memo, at: $0) } } }
            .onAppear { plop.projects.cards.know() }
    }
}

private struct MemoDay: View {
    let close: () -> Void
    let choose: (Date) -> Void
    @State private var isOpen = false

    var body: some View {
        Color.clear
            .modifier(DayWindow(isOpen: $isOpen, choose: choose))
            .task { isOpen = true }
            .onChange(of: isOpen) { if !isOpen { close() } }
            .accessibilityHidden(true)
    }
}
