#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 스레드를 여는 줄들(대화 열기, 결과 보기, 자세히 보기, 새 창, 탭 닫기). 탭과 오른쪽 칸은 창의 것이라 창이 지어 준다.
public struct ThreadWays {
    let lines: (Int) -> [MenuItem]

    public init(_ lines: @escaping (Int) -> [MenuItem]) { self.lines = lines }
}

public extension EnvironmentValues {
    @Entry var threadWays: ThreadWays?
}

extension View {
    /// 왼쪽 나무와 방의 카드에 있는 스레드 줄의 오른쪽 누르기 메뉴. 여는 줄들이 먼저다.
    func deskMenu(_ row: Bench, _ hand: Hand) -> some View { modifier(DeskHold(row: row, hand: hand)) }
}

private struct DeskHold: ViewModifier {
    let row: Bench
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.threadWays) private var ways

    func body(content: Content) -> some View {
        content
            .heldMenu { [ways?.lines(row.id) ?? []] + ThreadMenu(row: row, plop: plop, hand: hand, apart: nil).groups }
            .background {
                if let deed = hand.deed(on: row.id) {
                    ThreadDeed(kind: deed, thread: row.id, title: row.title, job: row.job, close: hand.drop).id(deed)
                }
            }
            .onAppear {
                // 메뉴는 열릴 때 한 번 지어진다. 그 뒤에 온 것은 보이지 않는다
                plop.projects.cards.know()
                plop.settings.permission.know()
            }
    }
}
#endif
