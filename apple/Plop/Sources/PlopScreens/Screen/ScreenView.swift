import PlopDesign
import PlopStore
import SwiftUI

/// 폰에서 그 Mac 의 화면을 보고 만지는 자리. Mac 앱에서는 누가 보고 있는지와 켜고 끄는 길을 보인다.
public struct ScreenView: View {
    public init() {}

    public var body: some View {
        #if os(iOS)
        FarPage()
        #else
        ScreenHere()
        #endif
    }
}

#if os(iOS)
private struct FarPage: View {
    @Environment(Plop.self) private var plop
    @Environment(\.scenePhase) private var scene
    @State private var sight: Far.Sight?

    var body: some View {
        ZStack {
            Far.page.ignoresSafeArea()
            if let sight { FarStage(sight: sight) }
        }
        .toolbarVisibility(.hidden, for: .navigationBar)
        .background { SwipeBack() }
        .task(id: plop.id) {
            let new = Far.Sight(plop)
            sight?.leave(forgets: true)
            sight = new
            #if DEBUG
            if Trial.showsFar { return new.pose() }
            #endif
            await new.appear()
        }
        // 뒤로 가면 곧바로 끊는다. 돌아오면 다시 묻지 않고 잇는다
        .onChange(of: scene) { _, now in
            switch now {
            case .background: sight?.leave(forgets: false)
            case .active: Task { await sight?.comeBack() }
            default: break
            }
        }
        // 보기만 하는 동안에도 화면이 꺼지지 않게
        .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
        .onDisappear {
            UIApplication.shared.isIdleTimerDisabled = false
            sight?.leave(forgets: true)
        }
    }
}

extension Far {
    static let page = Color(uiColor: .systemBackground)
}
#endif
