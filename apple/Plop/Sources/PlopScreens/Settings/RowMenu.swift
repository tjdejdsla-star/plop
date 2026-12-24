import PlopDesign
import SwiftUI

/// 줄 끝의 더 보기 단추.
struct RowMenu: View {
    private let words: String
    private let groups: () -> [[MenuItem]]
    @State private var isOpen = false

    init(_ words: String, _ groups: @escaping () -> [[MenuItem]]) {
        self.words = words
        self.groups = groups
    }

    var body: some View {
        Button { isOpen.toggle() } label: {
            Glyph(.dots, pick(14, 17), .medium)
                .foregroundStyle(isOpen ? Tone.strong : Tone.muted)
                .frame(width: pick(Extent.touch, 36), height: Extent.touch)
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .accessibilityLabel(words)
        .popup($isOpen) { MenuList(groups()) }
    }
}
