import SwiftUI

/// Mac 의 단축키 귀띔. `Keys("⌘K")`
public struct Keys: View {
    private let keys: String

    public init(_ keys: String) { self.keys = keys }

    public var body: some View {
        Text(keys)
            .type(.tag, .regular)
            .foregroundStyle(Tone.faint)
            .fixedSize()
            .accessibilityHidden(true)
    }
}

public extension View {
    /// Mac 에서 마우스를 올리면 나오는 도움말. 아이폰에서는 아무것도 하지 않는다. `tip("찾기", "⌘K")`
    @ViewBuilder func tip(_ words: String, _ keys: String? = nil) -> some View {
        if isMac { help(keys.map { "\(words) \($0)" } ?? words) } else { self }
    }
}
