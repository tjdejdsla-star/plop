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
            if let sight { FarStage(sight: sight) } else { Tone.page.ignoresSafeArea() }
        }
        .task(id: plop.id) {
            let new = Far.Sight(plop)
            sight?.leave(forgets: true)
            sight = new
            await new.appear()
        }
        // 뒤로 가면 곧바로 끊는다. 돌아오면 다시 묻지 않고 잇는다
        .onChange(of: scene) { _, now in
            switch now {
            case .background: sight?.leave(forgets: false)
            case .active: Task { await sight?.appear() }
            default: break
            }
        }
        .onDisappear { sight?.leave(forgets: true) }
    }
}

private struct FarStage: View {
    let sight: Far.Sight
    @Environment(\.accessibilityReduceMotion) private var calm

    private var isShowing: Bool {
        switch sight.phase {
        case .live, .joining(isAgain: true): true
        default: false
        }
    }

    var body: some View {
        Group {
            if isShowing {
                FarLive(sight: sight)
                    .toolbar(.hidden, for: .navigationBar, .tabBar)
                    .persistentSystemOverlays(.hidden)
            } else {
                Leaf(say("Mac 화면")) { FarGate(sight: sight) }
            }
        }
        .animation(calm ? nil : Move.small, value: isShowing)
    }
}
#endif
