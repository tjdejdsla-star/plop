import PlopDesign
import SwiftUI

/// 줄 끝의 더 보기 단추. 시스템의 메뉴가 뜬다.
struct RowMenu: View {
    private let words: String
    private let groups: () -> [[MenuItem]]

    init(_ words: String, _ groups: @escaping () -> [[MenuItem]]) {
        self.words = words
        self.groups = groups
    }

    var body: some View {
        Menu { MenuLines(groups()) } label: {
            Glyph(.dots, pick(14, 17), .medium)
                .foregroundStyle(Tone.muted)
                .frame(width: pick(Extent.touch, 36), height: Extent.touch)
                .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(DimStyle())
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(words)
    }
}
