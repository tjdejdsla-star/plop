import PlopData
import PlopDesign
import PlopStore
import SwiftUI

extension View {
    /// 아이폰 첫 화면의 위: 왼쪽 메뉴, 가운데 이음의 상태, 오른쪽 지난 대화. Mac 은 왼쪽 메뉴가 이것을 맡는다.
    func homeTop(_ plop: Plop, isFresh: Bool) -> some View { modifier(HomeTop(plop: plop, isFresh: isFresh)) }
}

private struct HomeTop: ViewModifier {
    let plop: Plop
    /// 안 본 답을 물방울이 품고 있다.
    let isFresh: Bool
    @Environment(\.go) private var go
    @Environment(\.openDrawer) private var openDrawer

    func body(content: Content) -> some View {
        #if os(iOS)
        content
            .topBar {
                HeadBar("plop", shown: false, lead: openDrawer.map { open in .menu { open() } }) {
                    GlassButton(.talk, isFresh ? say("지난 대화, 새 답이 있어요") : say("지난 대화")) { go(.record) }
                        .overlay(alignment: .topTrailing) {
                            Circle().fill(Tone.strong).frame(width: 7, height: 7).padding(11)
                                .scaleEffect(isFresh ? 1 : 0.01).opacity(isFresh ? 1 : 0).allowsHitTesting(false)
                        }
                        .animation(Move.small, value: isFresh)
                }
                .overlay { HomeState(plop: plop) }
            }
            .toolbarVisibility(.hidden, for: .navigationBar)
        #else
        content
        #endif
    }
}
