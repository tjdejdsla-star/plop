import SwiftUI

/// 판. 둥글기가 말풍선과 같다. `Card { Text("…") }`
public struct Card<Content: View>: View {
    private let pad: CGFloat
    private let content: Content

    public init(pad: CGFloat = Space.card, @ViewBuilder content: () -> Content) {
        self.pad = pad
        self.content = content()
    }

    public var body: some View {
        content
            .padding(pad)
            .frame(maxWidth: .infinity, alignment: .leading)
            .plate()
    }
}

public extension View {
    /// 카드 바탕과 가는 테두리만.
    func plate(_ fill: Color = Tone.card) -> some View {
        environment(\.glassRoom, .card)
            .background(fill, in: .bubble)
            .overlay { Bubble().strokeBorder(Tone.line, lineWidth: 1).allowsHitTesting(false) }
    }

    /// 테두리 없이 옅은 그늘로 떠 있는 판. 바탕에 바로 놓인 카드 하나에 쓴다.
    func floats() -> some View {
        environment(\.glassRoom, .card).background { Bubble().fill(Tone.card).shadow(color: .black.opacity(0.06), radius: 10, y: 3) }
    }

    /// 내 차례와 결과의 카드 판. 짧아도 둥글기가 그대로다. Mac 은 종이 위에 테두리만 있다.
    func askPlate(round: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: round, style: .continuous)
        return environment(\.glassRoom, .card)
            .background(pick(.clear, Tone.card), in: shape)
            .overlay { shape.strokeBorder(pick(Tone.edge, Tone.deep), lineWidth: 1).allowsHitTesting(false) }
    }
}

/// 가는 선. 점선은 쓰지 않는다.
public struct Hairline: View {
    private let from: CGFloat
    private let tone: Color
    private let height: CGFloat

    /// from 은 왼쪽에서 비울 만큼.
    public init(from: CGFloat = 0) { self.init(from: from, Tone.line) }

    init(from: CGFloat, _ tone: Color, height: CGFloat = 1) { (self.from, self.tone, self.height) = (from, tone, height) }

    public var body: some View {
        Rectangle().fill(tone).frame(height: height).padding(.leading, from).accessibilityHidden(true)
    }
}

/// 구획 이름. 오른쪽에 작은 단추를 둘 수 있다.
public struct SectionHead<Tail: View>: View {
    private let title: String
    private let count: Int
    private let tail: Tail

    public init(_ title: String, count: Int = 0, @ViewBuilder tail: () -> Tail = { EmptyView() }) {
        self.title = title
        self.count = count
        self.tail = tail()
    }

    public var body: some View {
        HStack(spacing: Space.small) {
            Text(title).type(pick(.sub, .tag), .semibold).foregroundStyle(Tone.faint).accessibilityAddTraits(.isHeader)
            if count > 0 { Text("\(count)").type(.sub).foregroundStyle(Tone.trace) }
            Spacer(minLength: 0)
            tail
        }
        .frame(minHeight: pick(24, 28))
    }
}

/// 한 줄 귀띔. 단추나 칸 아래에 붙인다.
public struct Hint: View {
    private let words: String
    private let icon: Icon?

    public init(_ words: String, _ icon: Icon? = nil) {
        self.words = words
        self.icon = icon
    }

    public var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if let icon { Glyph(icon, 12) }
            Text(words).type(.sub)
        }
        .foregroundStyle(Tone.faint)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
