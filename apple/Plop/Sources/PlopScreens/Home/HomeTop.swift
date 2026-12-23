import PlopData
import PlopDesign
import PlopStore
import SwiftUI

extension View {
    /// 아이폰 첫 화면의 위: 왼쪽 메뉴, 가운데 이음의 상태, 오른쪽 지난 대화. Mac 은 왼쪽 메뉴가 이것을 맡는다.
    func homeTop(_ plop: Plop, isHolding: Bool) -> some View { modifier(HomeTop(plop: plop, isHolding: isHolding)) }
}

private struct HomeTop: ViewModifier {
    let plop: Plop
    /// 안 본 답을 물방울이 품고 있다.
    let isHolding: Bool
    @Environment(\.go) private var go

    func body(content: Content) -> some View {
        #if os(iOS)
        content
            .navigationTitle(say("plop"))
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) { BarMenu(.menu, say("메뉴")) { groups } }
                ToolbarItem(placement: .principal) { HomeState(plop: plop) }
                ToolbarItem(placement: .topBarTrailing) {
                    Button { go(.record) } label: {
                        Glyph(.talk, 17, .medium).overlay(alignment: .topTrailing) {
                            Circle().fill(Tone.strong).frame(width: 7, height: 7).offset(x: 3, y: -2).scaleEffect(isHolding ? 1 : 0.01).opacity(isHolding ? 1 : 0)
                        }
                        .animation(Move.small, value: isHolding)
                    }
                    .accessibilityLabel(isHolding ? say("지난 대화, 새 답이 있어요") : say("지난 대화"))
                }
            }
        #else
        content
        #endif
    }

    private var groups: [[MenuItem]] {
        let count = plop.work.count
        return [
            [
                MenuItem(say("내 차례"), .tray, sub: count > 0 ? say("\(count)개") : nil) { go(.turns) },
                MenuItem(say("만든 것"), .made) { go(.made) },
                MenuItem(say("자동화"), .auto) { go(.auto(.bookings)) },
                MenuItem(say("지난 대화"), .history) { go(.record) },
            ],
            [MenuItem(say("설정"), .settings) { go(.settings(nil)) }, MenuItem(say("도움말"), .help) { go(.help) }],
        ]
    }
}
