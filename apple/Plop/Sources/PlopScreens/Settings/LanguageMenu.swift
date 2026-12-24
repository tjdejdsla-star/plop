#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 처음 안내의 오른쪽 위에서 말을 고른다.
public struct LanguageMenu: View {
    @AppStorage(Taste.Key.language) private var language = Language.system
    @Environment(Plop.self) private var plop

    public init() {}

    public var body: some View {
        DeskMenu(say("언어")) {
            [Language.allCases.map { one in MenuItem(one.name, chosen: one == language) { speak(one) } }]
        } face: {
            HStack(spacing: 5) {
                Glyph(.site, 12)
                Text(shown).type(13)
                Glyph(.down, 9, .semibold)
            }
            .foregroundStyle(Tone.faint)
            .padding(.horizontal, 6)
            .frame(height: 28)
        }
        .fixedSize()
    }

    /// 시스템을 따르는 동안에는 지금 보이는 말의 이름.
    private var shown: String {
        guard language == .system else { return language.name }
        return Bundle.main.preferredLocalizations.first?.hasPrefix("en") == true ? Language.english.name : Language.korean.name
    }

    private func speak(_ new: Language) {
        guard new != language else { return }
        language = new
        Taste.speak(new)
        plop.set(language: new)
        plop.remark(say("언어는 plop 을 껐다 켜면 바뀌어요."))
    }
}
#endif
