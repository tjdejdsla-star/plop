import PlopDesign
import SwiftUI

/// 위 막대에서 메뉴를 여는 단추. 아이폰은 시스템의 메뉴를 쓴다.
///
///     BarMenu(.dots, say("더 보기")) { [[MenuItem(say("이름 바꾸기"), .rename) { … }]] }
public struct BarMenu: View {
    private let icon: Icon
    private let words: String
    private let isBare: Bool
    private let groups: () -> [[MenuItem]]
    @State private var open = false

    /// `isBare` 는 아이폰에서 유리 없이 그림만 두는 것(메모 하나).
    public init(_ icon: Icon, _ words: String, isBare: Bool = false, _ groups: @escaping () -> [[MenuItem]]) {
        self.icon = icon
        self.words = words
        self.isBare = isBare
        self.groups = groups
    }

    public var body: some View {
        #if os(macOS)
        GlassButton(icon, words) { open.toggle() }
            .popup($open) { MenuList(groups()) }
        #else
        Menu { MenuLines(groups()) } label: {
            if isBare {
                Glyph(icon, 17, .semibold).foregroundStyle(Tone.strong).frame(width: Extent.touch, height: Extent.touch).contentShape(Rectangle())
            } else {
                GlassMark(icon)
            }
        }
        .accessibilityLabel(words)
        #endif
    }
}
