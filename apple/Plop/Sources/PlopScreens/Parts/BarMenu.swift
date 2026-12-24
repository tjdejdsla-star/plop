import PlopDesign
import SwiftUI

/// 위 막대에서 메뉴를 여는 단추. 아이폰은 시스템의 메뉴를 쓴다.
///
///     BarMenu(.dots, say("더 보기")) { [[MenuItem(say("이름 바꾸기"), .rename) { … }]] }
public struct BarMenu: View {
    private let icon: Icon
    private let words: String
    private let groups: () -> [[MenuItem]]
    @State private var open = false

    public init(_ icon: Icon, _ words: String, _ groups: @escaping () -> [[MenuItem]]) {
        self.icon = icon
        self.words = words
        self.groups = groups
    }

    public var body: some View {
        #if os(macOS)
        GlassButton(icon, words) { open.toggle() }
            .popup($open) { MenuList(groups()) }
        #else
        Menu { MenuLines(groups()) } label: { GlassMark(icon) }.accessibilityLabel(words)
        #endif
    }
}
