#if os(macOS)
import PlopDesign
import SwiftUI

/// Mac 의 살펴보기 칸에 놓인 화면은 머리 없이 내용을 다 쓰고, 이름과 단추는 아래 한 줄에 둔다.
public struct LeafFoot {
    /// "작업 #7"
    let words: String
    let hint: String
    let open: (() -> Void)?

    /// open 은 맨 오른쪽 단추가 여는 것, hint 는 그 이름.
    public init(_ words: String, _ hint: String = "", open: (() -> Void)? = nil) {
        self.words = words
        self.hint = hint
        self.open = open
    }
}

public extension EnvironmentValues {
    @Entry var leafFoot: LeafFoot?
}

struct FootLeaf<Content: View, Tail: View>: View {
    let foot: LeafFoot
    let content: Content
    let tail: Tail

    var body: some View {
        VStack(spacing: 0) {
            content.frame(maxWidth: .infinity, maxHeight: .infinity)
            FootLine(foot: foot) { Text(foot.words).foregroundStyle(Tone.muted) } tail: { tail }
        }
    }
}

struct FootLine<Lead: View, Tail: View>: View {
    let foot: LeafFoot
    @ViewBuilder let lead: Lead
    @ViewBuilder let tail: Tail

    var body: some View {
        HStack(spacing: 10) {
            lead
            Spacer(minLength: 0)
            tail.bareButtons()
            if let open = foot.open { DeskButton(.open, foot.hint, size: 13, side: 25, action: open) }
        }
        .type(12.5)
        .lineLimit(1)
        .padding(.horizontal, 16)
        .frame(height: 42)
        .background(Tone.side)
    }
}
#endif
