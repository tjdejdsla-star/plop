import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 큰 창 위에 처음 안내를 덮을지. 본체를 켜는 앱에서만 본다: 연습용 본체에 붙은 시험판에는 `Keeper` 가 없다.
struct FirstGate: View {
    @Environment(Plop.self) private var plop
    @Environment(Keeper.self) private var keeper: Keeper?
    /// 한 번 떴으면 끝까지 간다. 옛 자료를 가져오면 본체는 안내가 끝난 것으로 치지만 권한은 아직이다.
    @State private var isOn = false
    /// AI 없이 둘러보는 중.
    @State private var isLoose = false
    /// 로그인할 때 켜기와 알림 허용을 한 번 챙겼다.
    @AppStorage("first.settled") private var isSettled = false
    @Environment(\.appearsActive) private var isFront

    var body: some View {
        ZStack(alignment: .top) {
            if isOn {
                FirstSheet(plop: plop, skip: { (isOn, isLoose) = (false, true) }, done: finish)
                    .transition(.opacity.combined(with: .scale(scale: 0.98)))
            } else {
                CoreLine().frame(maxWidth: 420).padding(.top, 60)
            }
        }
        .animation(.easeOut(duration: 0.22), value: isOn)
        .onChange(of: isNeeded, initial: true) { if isNeeded { isOn = true } }
        .task(id: isBack) { if isBack { await settle() } }
    }

    /// 본체가 켜지기를 기다리는 동안은 첫 화면의 물방울이 말한다.
    private var isNeeded: Bool {
        guard keeper != nil, plop.id == Computer.hereID, plop.reach == .live, let first = plop.home.firstRun, first.isShown else { return false }
        return !(isLoose && first.hasNoAI)
    }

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
