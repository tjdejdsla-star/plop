import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// Mac 창의 틀: 위 막대, 왼쪽 메뉴, 가운데, 옆 칸.
struct MacRoot: View {
    let computers: Computers
    @State private var studio: Studio

    init(computers: Computers, place: Place) {
        self.computers = computers
        _studio = State(initialValue: Studio(place))
    }

    var body: some View {
        if let plop = computers.plop {
            VStack(spacing: 0) {
                TitleBar(studio: studio)
                HStack(spacing: 0) {
                    Rail(studio: studio, turns: plop.work.count)
                    Split("side", .trailing, width: 420, range: 320...760, shown: studio.scene.side != nil) {
                        if let side = studio.scene.side {
                            pane { PlaceView(side).id(side) }
                                .environment(\.leave, Leave { studio.closeSide() })
                                .padding(.leading, 7)
                        }
                    } main: {
                        pane { PlaceView(studio.scene.main).id(studio.scene.main) }
                    }
                    .padding(.trailing, 9)
                }
                StatusLine(plop: plop)
            }
            .background(Tone.desk)
            .words(of: plop)
            .groundwork()
            .environment(plop)
            .environment(computers)
            .environment(\.go, Go { studio.go($0) })
            .onAppear { computers.appear() }
        } else {
            PairView().groundwork()
        }
    }

    private func pane(@ViewBuilder _ content: () -> some View) -> some View {
        content()
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Tone.page)
            .clipShape(RoundedRectangle(cornerRadius: Round.large))
            .overlay { RoundedRectangle(cornerRadius: Round.large).strokeBorder(Tone.line, lineWidth: 0.5).allowsHitTesting(false) }
    }
}

/// 창 위: 오간 길, 찾기.
struct TitleBar: View {
    let studio: Studio

    var body: some View {
        HStack(spacing: Space.small) {
            GlassGroup {
                HStack(spacing: 2) {
                    GlassButton(.back, say("뒤로"), size: .small, keys: "⌘[") { studio.back() }.disabled(!studio.canGoBack)
                    GlassButton(.next, say("앞으로"), size: .small, keys: "⌘]") { studio.forward() }.disabled(!studio.canGoAhead)
                }
            }
            Spacer()
            GlassButton(say("찾기"), .search, size: .small) { studio.go(.search) }
            Spacer()
        }
        // 창의 신호등 단추가 앉는 자리
        .padding(.leading, 92)
        .padding(.trailing, Space.medium)
        .frame(height: 48)
    }
}

/// 창 아래: 이어짐과 쓴 양.
struct StatusLine: View {
    let plop: Plop

    var body: some View {
        HStack(spacing: Space.medium) {
            Spacer()
            Text(plop.reach == .live ? say("연결됨") : say("연결하는 중")).type(.tag, .regular).foregroundStyle(Tone.faint)
        }
        .padding(.horizontal, Space.large)
        .frame(height: 26)
    }
}
