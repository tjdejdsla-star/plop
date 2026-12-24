import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 폰에서 보는 Mac 의 허용 창. plop 이 대신 누르지 않고, 화면 보기의 그 자리로 데려가 사람이 보고 누르게 한다.
/// Mac 앱에서는 창이 눈앞에 있으므로 아무것도 보이지 않는다. 뜬 창이 없을 때도 자리를 차지하지 않는다.
public struct MacAskCard: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    /// 닫아 둔 창. Mac 에는 그대로 떠 있고, 다른 창이 뜨면 다시 보인다.
    @State private var hidden: Int?

    public init() {}

    public var body: some View {
        #if os(iOS)
        ZStack {
            if let ask = plop.work.macAsks.first, ask.id != hidden { card(ask, plop.work.macAsks.count).transition(.scale(scale: 0.97, anchor: .top).combined(with: .opacity)) }
        }
        .animation(Move.small, value: plop.work.macAsks.first?.id == hidden)
        .animation(Move.small, value: plop.work.macAsks)
        #endif
    }

    #if os(iOS)
    private func card(_ ask: MacAsk, _ count: Int) -> some View {
        Card {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 6) {
                    Glyph(ask.canAnswerAfar ? .mac : .lock, 11.5, .semibold)
                    Text(ask.canAnswerAfar ? say("Mac 권한") : say("Mac 암호 확인")).type(.sub, .semibold)
                }
                .foregroundStyle(Tone.muted)
                Text(ask.canAnswerAfar ? count > 1 ? say("허용 요청 \(count)건") : say("허용 여부를 선택하세요") : say("Mac 이 암호를 묻고 있어요"))
                    .type(.head).foregroundStyle(Tone.strong).contentTransition(.opacity).padding(.top, 6)
                Text(ask.canAnswerAfar ? count > 1 ? say("하나를 누르면 다음 창이 보여요") : ask.words : say("Mac 앞에서 넣어 주세요"))
                    .type(.sub).foregroundStyle(Tone.muted).padding(.top, 3)
                HStack(spacing: 10) {
                    GlassButton(say("Mac 화면 전체 보기"), nil, .main, wide: true) { go(.screen) }
                    GlassButton(say("닫기"), wide: true) {
                        hidden = ask.id
                        plop.remark(say("Mac 창은 열려 있어요"))
                    }
                    .frame(width: 110)
                }
                .padding(.top, 12)
            }
        }
        .accessibilityElement(children: .contain)
    }
    #endif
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
