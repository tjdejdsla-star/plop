import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 큰 창 위에 처음 안내를 덮을지. 본체를 켜는 앱에서만 본다: 연습용 본체에 붙은 시험판에는 `Keeper` 가 없다.
struct FirstGate: View {
    @Environment(Plop.self) private var plop
    @Environment(Keeper.self) private var keeper: Keeper?
    /// 한 번 시작했으면 끝까지 간다. 옛 자료를 가져오면 본체는 안내가 끝난 것으로 치지만 권한은 아직이다.
    @State private var isOn = false

    var body: some View {
        ZStack(alignment: .top) {
            if keeper != nil, isOn || isNeeded {
                FirstGuide(plop: plop, done: finish).onAppear { isOn = true }.transition(.opacity)
            } else {
                CoreLine().frame(maxWidth: 420).padding(.top, 60)
            }
        }
        .animation(Move.small, value: isOn)
    }

    /// 아직 한 번도 이어 본 적이 없으면(남겨 둔 것이 없으면) 본체가 켜지기를 물방울과 함께 기다린다.
    private var isNeeded: Bool { plop.id == Computer.hereID && (plop.home.firstRun?.isShown ?? true) }

    private func finish() {
        isOn = false
        try? LoginItem.turn(on: true)
    }
}
