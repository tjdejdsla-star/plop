import SwiftUI

/// 고를 것 하나. `Chooser` 와 `ValueRow` 가 함께 쓴다.
public struct Choice<Value: Hashable>: Identifiable {
    public let value: Value
    public let title: String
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

/// 칸을 고르는 꼴.
public enum ChooserLook: Sendable {
    /// 글자 아래의 선. 화면의 구획을 나눈다. 아이폰은 칸이 모두 같은 너비로 화면을 채운다.
    case line
    /// 회색 자리 위의 흰 알약. 카드나 설정 안에서 값 하나를 고른다.
    case track
    /// 고른 칸에만 옅은 판. Mac 의 좁은 칸 머리에 쓴다.
    case plate
}

/// 위쪽에서 구획을 고르는 단추. 고른 자리의 선이나 판이 옮겨 간다.
/// `Chooser($part, [Choice(.talk, "대화"), Choice(.file, "파일", count: 3)])`
public struct Chooser<Value: Hashable>: View {
    @Binding private var chosen: Value
    private let choices: [Choice<Value>]
    private let look: ChooserLook
    private let wide: Bool
    @Environment(\.accessibilityReduceMotion) private var calm

    /// wide 면 칸을 같은 너비로 나눠 자리를 채운다. 자리가 모자라면 옆으로 구른다.
    public init(_ chosen: Binding<Value>, _ choices: [Choice<Value>], _ look: ChooserLook = .line, wide: Bool = false) {
        _chosen = chosen
        self.choices = choices
        self.look = look
        self.wide = wide || (look == .line && !isMac)
    }

    public var body: some View {
        ViewThatFits(in: .horizontal) {
            track
            rolling
        }
        .background(look == .track ? Tone.well : .clear, in: pan)
        .background(alignment: .bottom) { if look == .line { Hairline() } }
        .feel(chosen)
    }

    /// 가장자리에 걸쳐 잘린 칸을 골라도, 고른 채로 열려도 그 칸이 다 보이게 굴린다.
    private var rolling: some View {
        ScrollViewReader { place in
            ScrollView(.horizontal) { track }
                .scrollIndicators(.hidden)
                .clipShape(look == .track ? pan : AnyShape(Rectangle()))
                .onChange(of: chosen, initial: true) { was, now in
                    withAnimation(calm || was == now ? nil : .smooth(duration: 0.3)) { place.scrollTo(now, anchor: .center) }
                }
        }
    }

    private var track: some View {
        HStack(spacing: gap) {
            ForEach(choices) { choice in
                Button { chosen = choice.value } label: { segment(choice, on: choice.value == chosen) }
                    .buttonStyle(SegmentStyle())
                    .spot(choice.value == chosen)
                    .accessibilityAddTraits(choice.value == chosen ? .isSelected : [])
            }
        }
        .modifier(Slide(look: look))
        .padding(look == .track ? pick(2, 3) : 0)
    }

    /// 회색 자리의 모양. Mac 은 모서리만 둥근 낮은 칸이다.
    private var pan: AnyShape { pick(AnyShape(RoundedRectangle(cornerRadius: 8, style: .continuous)), AnyShape(Capsule())) }

    private func segment(_ choice: Choice<Value>, on: Bool) -> some View {
        HStack(spacing: pick(5, 6)) {
            if let icon = choice.icon { Glyph(icon, pick(look == .track ? 10 : 13, 15), .medium, filled: on) }
            // 굵기가 바뀌어도 칸 너비가 그대로이게, 굵은 글의 자리를 미리 잡는다
            Text(choice.title).type(step, .semibold).lineLimit(1).hidden()
                .overlay { Text(choice.title).type(step, on || !isMac ? .semibold : look == .track ? .regular : .medium).lineLimit(1).fixedSize() }
            if choice.count > 0 { Text("\(choice.count)").type(.sub, .medium).opacity(0.7) }
        }
        .foregroundStyle(on ? Tone.strong : look == .track ? pick(Tone.muted, Tone.faint) : Tone.faint)
        .padding(.horizontal, side)
        .frame(maxWidth: wide ? .infinity : nil)
        .frame(minHeight: height)
        .contentShape(Rectangle())
    }

    private var step: TypeStep { look == .line ? pick(.sub, .value) : pick(.sub, .pill) }

    private var gap: CGFloat {
        switch look {
        case .line: pick(18, 0)
        case .track: pick(2, 0)
        case .plate: 0
        }
    }

    private var side: CGFloat {
        switch look {
        case .line: pick(0, 6)
        case .track: pick(12, 14)
        case .plate: 10
        }
    }

    private var height: CGFloat {
        switch look {
        case .line: pick(36, 42)
        case .track: pick(24, 34)
        case .plate: pick(26, 34)
        }
    }
}

/// 고른 자리를 따라다니는 것. 선은 용수철로, 판은 물방울처럼 옮겨 간다.
private struct Slide: ViewModifier {
    let look: ChooserLook

    func body(content: Content) -> some View {
        switch look {
        case .line:
            content.overlayPreferenceValue(SpotKey.self) { spot in
                GeometryReader { space in
                    if let spot {
                        let place = space[spot]
                        Rectangle().fill(Tone.strong)
                            // 아이폰은 아래의 옅은 선이 끊기지 않고 고른 자리의 선을 받친다
                            .frame(width: place.width, height: pick(2, 1))
                            .offset(x: place.minX, y: place.maxY - 2)
                            .animation(Move.small, value: place)
                            .lively(place)
                    }
                }
                .allowsHitTesting(false)
            }
            .transformPreference(SpotKey.self) { $0 = nil }
        case .track: content.dropSelection(.horizontal, radius: pick(6, 100), tone: Tone.tile, isRaised: true)
        case .plate: content.dropSelection(.horizontal, radius: Round.small)
        }
    }
}

private struct SegmentStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.6 : 1)
    }
}
