import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 폰에서 보는 "Mac 에 허용 창이 떴어요". plop 이 대신 누르지 않고, 화면 보기의 그 자리로 데려가 사람이 보고 누르게 한다.
/// Mac 앱에서는 창이 눈앞에 있으므로 아무것도 보이지 않는다. 뜬 창이 없을 때도 자리를 차지하지 않는다.
public struct MacAskCard: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    public init() {}

    public var body: some View {
        #if os(iOS)
        if let ask = plop.work.macAsks.first {
            Card {
                VStack(alignment: .leading, spacing: Space.medium) {
                    HStack(alignment: .firstTextBaseline, spacing: Space.small) {
                        Glyph(.mac, 14, .medium).foregroundStyle(Tone.muted).accessibilityHidden(true)
                        Text(plop.work.macAsks.count > 1 ? say("Mac 에 허용 창이 \(plop.work.macAsks.count)개 떴어요") : say("Mac 에 허용 창이 떴어요")).type(.sub).foregroundStyle(Tone.muted)
                    }
                    Text(ask.words).type(.head).foregroundStyle(Tone.strong)
                    Text(ask.canAnswerAfar ? say("Mac 화면을 열면 그 창이 크게 보여요. 읽어 보고 눌러 주세요.") : say("암호나 지문이 필요한 창은 폰에서 답할 수 없어요. Mac 앞에서 답해 주세요."))
                        .type(.sub).foregroundStyle(Tone.muted)
                    if ask.canAnswerAfar { GlassButton(say("화면에서 답하기"), nil, .main, wide: true) { go(.screen) } }
                }
            }
            .transition(.opacity)
        }
        #endif
    }
}

extension MacAsk {
    var words: String {
        switch kind {
        case .permission: say("앱이 권한을 묻고 있어요")
        case .app: say("처음 여는 앱을 열어도 되는지 묻고 있어요")
        case .control: say("앱이 이 Mac 을 다루게 할지 묻고 있어요")
        case .password: say("Mac 암호를 묻고 있어요")
        case .touch: say("Touch ID 나 암호를 묻고 있어요")
        }
    }
}
