import SwiftUI

/// 고를 것 하나. `Chooser` 와 `ValueRow` 가 함께 쓴다.
public struct Choice<Value: Hashable>: Identifiable {
    public let value: Value
    let title: String
    let sub: String?
    let icon: Icon?
    let count: Int
    public var id: Value { value }

    public init(_ value: Value, _ title: String, _ icon: Icon? = nil, sub: String? = nil, count: Int = 0) {
        self.value = value
        self.title = title
        self.icon = icon
        self.sub = sub
        self.count = count
    }
}

/// 위쪽에서 구획을 고르는 단추. 고른 자리의 판이 물방울처럼 옮겨 간다.
/// `Chooser($part, [Choice(.talk, "대화"), Choice(.file, "파일", count: 3)])`
public struct Chooser<Value: Hashable>: View {
    @Binding private var chosen: Value
    private let choices: [Choice<Value>]
    private let wide: Bool
    @Environment(\.accessibilityReduceMotion) private var calm

    /// wide 면 칸을 같은 너비로 나눠 자리를 채운다. 자리가 모자라면 옆으로 구른다.
    public init(_ chosen: Binding<Value>, _ choices: [Choice<Value>], wide: Bool = false) {
        _chosen = chosen
        self.choices = choices
        self.wide = wide
    }

    public var body: some View {
        ViewThatFits(in: .horizontal) {
            track
            rolling
        }
        .glass(Capsule())
        .feel(chosen)
    }

    /// 가장자리에 걸쳐 잘린 칸을 골라도, 고른 채로 열려도 그 칸이 다 보이게 굴린다.
    private var rolling: some View {
        ScrollViewReader { place in
            ScrollView(.horizontal) { track }
                .scrollIndicators(.hidden)
                .clipShape(Capsule())
                .onChange(of: chosen, initial: true) { was, now in
                    withAnimation(calm || was == now ? nil : .smooth(duration: 0.3)) { place.scrollTo(now, anchor: .center) }
                }
        }
    }

    private var track: some View {
        HStack(spacing: 0) {
            ForEach(choices) { choice in
                Button { chosen = choice.value } label: { segment(choice, on: choice.value == chosen) }
                    .buttonStyle(SegmentStyle())
                    .spot(choice.value == chosen)
                    .accessibilityAddTraits(choice.value == chosen ? .isSelected : [])
            }
        }
        .dropSelection(.horizontal, radius: 100)
        .padding(3)
    }

    private func segment(_ choice: Choice<Value>, on: Bool) -> some View {
        HStack(spacing: 5) {
            if let icon = choice.icon { Glyph(icon, pick(13, 15), .medium, filled: on) }
            // 굵기가 바뀌어도 칸 너비가 그대로이게, 굵은 글의 자리를 미리 잡는다
            Text(choice.title).type(pick(.sub, .row), .semibold).lineLimit(1).hidden()
                .overlay { Text(choice.title).type(pick(.sub, .row), on ? .semibold : .medium).lineLimit(1).fixedSize() }
            if choice.count > 0 {
                Text("\(choice.count)").type(.tag).foregroundStyle(Tone.faint)
            }
        }
        .foregroundStyle(on ? Tone.strong : Tone.muted)
        .padding(.horizontal, pick(12, 16))
        .frame(maxWidth: wide ? .infinity : nil)
        .frame(minHeight: pick(26, 38))
        .contentShape(Rectangle())
    }
}

private struct SegmentStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.6 : 1)
    }
}
