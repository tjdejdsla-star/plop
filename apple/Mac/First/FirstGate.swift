import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 큰 창 위에 처음 안내를 덮을지. 본체를 켜는 앱에서만 본다: 연습용 본체에 붙은 시험판에는 `Keeper` 가 없다.
struct FirstGate: View {
    @Environment(Plop.self) private var plop
    @Environment(Keeper.self) private var keeper: Keeper?
    /// "시작하기"를 눌렀으면 끝까지 간다. 옛 자료를 가져오면 본체는 안내가 끝난 것으로 치지만 권한은 아직이다.
    @State private var isOn = false
    /// 로그인할 때 켜기와 알림 허용을 한 번 챙겼다.
    @AppStorage("first.settled") private var isSettled = false
    @Environment(\.appearsActive) private var isFront

    var body: some View {
        ZStack(alignment: .top) {
            if keeper != nil, isOn || isNeeded {
                FirstGuide(plop: plop, began: { isOn = true }, done: finish).transition(.opacity)
            } else {
                CoreLine().frame(maxWidth: 420).padding(.top, 60)
            }
        }
        .animation(Move.small, value: isOn)
        .animation(Move.small, value: isNeeded)
        .task(id: isBack) { if isBack { await settle() } }
    }

    /// 아직 한 번도 이어 본 적이 없으면(남겨 둔 것이 없으면) 본체가 켜지기를 물방울과 함께 기다린다.
    /// 이미 쓰던 자료에 이어졌으면(앱만 다시 깔았을 때) 시작하기를 누르기 전에 안내가 걷힌다.
    private var isNeeded: Bool { plop.id == Computer.hereID && (plop.home.firstRun?.isShown ?? true) }

    /// 쓰던 자료에 이어져 안내를 보지 않은 사람. 창을 처음 앞에 두었을 때 안내가 하던 두 가지를 챙긴다.
    private var isBack: Bool { !isSettled && !isOn && isFront && keeper != nil && plop.id == Computer.hereID && plop.home.firstRun?.isShown == false }

    /// 이것이 없으면 알림이 까닭 없이 오지 않고, 컴퓨터를 다시 켠 뒤에는 메뉴 막대에도 없다.
    private func settle() async {
        isSettled = true
        try? LoginItem.turn(on: true)
        if await Permit.now() == .unasked { _ = await Permit.ask() }
    }

    private func finish() {
        isOn = false
        isSettled = true
        try? LoginItem.turn(on: true)
    }
}
