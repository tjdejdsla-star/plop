import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 서랍의 맨 아래: 왼쪽 물방울은 새 대화, 오른쪽은 찾기와 설정.
public struct DrawerFoot: View {
    @Environment(Plop.self) private var plop
    @Environment(\.stand) private var stand
    @Environment(\.go) private var go

    public static let height: CGFloat = 62

    public init() {}

    public var body: some View {
        HStack(spacing: 0) {
            Button {
                Taste.drip()
                plop.newTalk()
                stand(.home)
                plop.pens[.home].isTyping = true
            } label: {
                WaterDrop(radius: 9.5).frame(width: 46, height: 46).glass(Circle(), interactive: true).contentShape(Circle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("새 대화"))
            Spacer(minLength: 0)
            HStack(spacing: 0) {
                button(.search, say("찾기")) { go(.search) }
                button(.settings, say("설정")) { go(.settings(nil)) }
            }
            .padding(.horizontal, 5)
            .glass(Capsule())
        }
        .padding(.horizontal, Space.wide)
        .padding(.bottom, 10)
        .padding(.top, 6)
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    private func button(_ icon: Icon, _ words: String, press: @escaping () -> Void) -> some View {
        Button(action: press) { Glyph(icon, 18, .medium).foregroundStyle(Tone.strong).frame(width: 46, height: 46).contentShape(Rectangle()) }
            .buttonStyle(.plain)
            .accessibilityLabel(words)
    }
}
