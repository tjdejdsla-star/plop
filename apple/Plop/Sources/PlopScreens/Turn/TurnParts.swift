import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 여럿 가운데 고르기. 누르면 바로 답이 된다.
struct ChoiceRows: View {
    let acts: [Need.Act]
    /// 앞에 글쇠 번호를 보인다.
    let counts: Bool
    let press: (Need.Act) -> Void
    @Environment(\.go) private var go

    var body: some View {
        VStack(spacing: Space.tight + 2) {
            ForEach(Array(acts.enumerated()), id: \.element.id) { i, act in
                HStack(spacing: Space.small) {
                    Button { press(act) } label: { face(act, i) }.buttonStyle(ChoiceStyle())
                    if let job = act.job {
                        // 고르면 그 안이 바로 원본에 들어간다. 고르기 앞에 열어 볼 수 있어야 한다
                        GlassButton(say("결과 보기"), size: .small) { go(.result(job)) }.accessibilityLabel(say("\(act.label)의 결과 보기"))
                    }
                }
            }
        }
    }

    private func face(_ act: Need.Act, _ i: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small + 2) {
            #if os(macOS)
            if counts, i < 3 { Text("\(i + 1)").type(.sub).foregroundStyle(Tone.faint) }
            #endif
            VStack(alignment: .leading, spacing: 2) {
                Text(act.label).type(.row, act.isBest ? .semibold : .medium).foregroundStyle(Tone.strong)
                if let sub = act.sub { Text(sub).type(.sub).foregroundStyle(Tone.muted) }
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            if act.isBest { Text(say("추천")).type(.tag, .semibold).foregroundStyle(Tone.muted) }
        }
        .padding(.horizontal, Space.medium + 2)
        .padding(.vertical, Space.small + 2)
        .frame(minHeight: Extent.touch)
        .contentShape(Rectangle())
    }
}

private struct ChoiceStyle: ButtonStyle {
    @State private var over = false

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: Round.medium, style: .continuous)
        configuration.label
            .background(Tone.fill, in: shape)
            .background(over || configuration.isPressed ? Tone.hover : .clear, in: shape)
            .onHover { over = $0 }
    }
}

/// 카드 안에서 직접 쓰는 한 줄.
struct WriteRow: View {
    let hint: String
    let send: (String) -> Void
    @State private var text = ""

    var body: some View {
        HStack(spacing: Space.small) {
            Field($text, hint, done: run)
            if !text.isEmpty { GlassButton(.send, say("보내기"), .main, action: run).transition(.opacity) }
        }
        .animation(Move.small, value: text.isEmpty)
    }

    private func run() {
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if !said.isEmpty { send(said) }
    }
}

/// 접어 둔 원래 명령이나 주소. 그 자리에서 펼치고, 길면 네 줄 높이 안에서 구른다.
struct ExactFold: View {
    let exact: Need.Exact
    @State private var open = false
    @State private var tall: CGFloat = 0
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            WordButton(open ? say("\(exact.name) 접기") : say("\(exact.name) 보기"), .down, step: .sub) { withAnimation(Move.small) { open.toggle() } }
                .accessibilityAddTraits(open ? .isSelected : [])
            if open { box }
        }
        .padding(.vertical, -Space.tight)
    }

    private var box: some View {
        let limit = 18 * 4.4 * TypeStep.sub.factor(textSize)
        return ScrollView {
            Text(exact.text)
                .type(.sub).monospaced()
                .foregroundStyle(Tone.text)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { tall = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(max(tall, 18), limit))
        .padding(.horizontal, Space.medium)
        .padding(.vertical, Space.small + 2)
        .background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
    }
}

/// 몇 줄까지만 보이고, 잘렸으면 펼칠 수 있는 글.
struct FoldText: View {
    private let text: String
    private let lines: Int
    @State private var open = false
    @State private var whole: CGFloat = 0
    @State private var shown: CGFloat = 0

    init(_ text: String, lines: Int) {
        self.text = text
        self.lines = lines
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(text).type(.sub).foregroundStyle(Tone.muted)
                .lineLimit(open ? nil : lines)
                .frame(maxWidth: .infinity, alignment: .leading)
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { shown = $0 }
                .background(alignment: .top) {
                    Text(text).type(.sub).fixedSize(horizontal: false, vertical: true).hidden().accessibilityHidden(true)
                        .onGeometryChange(for: CGFloat.self, of: \.size.height) { whole = $0 }
                }
            if whole > shown + 2, !open { WordButton(say("자세히"), step: .sub) { withAnimation(Move.small) { open = true } } }
        }
    }
}

/// 다른 스레드와 같은 것을 고치고 있다.
struct ClashLine: View {
    let clash: Need.Clash

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            if !clash.ais.isEmpty { EngineDots(clash.ais.map(\.dot)) }
            VStack(alignment: .leading, spacing: 2) {
                Text(clash.text).type(.sub, .medium).foregroundStyle(Tone.text)
                if let sub = clash.sub { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
            }
        }
    }
}

/// 어디서 보면 되는지와 그곳으로 가는 길.
struct PlaceLine: View {
    let need: Need
    @Environment(\.openURL) private var open

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let place = need.place, place != need.line { Text(place).type(.sub).foregroundStyle(Tone.muted) }
            if let web = need.web { WordButton(need.placeLabel ?? web.host() ?? web.absoluteString, .open, step: .sub) { open(web) } }
        }
        .padding(.vertical, -Space.tight)
    }
}

/// 옆으로 놓다가 모자라면 다음 줄로 넘어간다.
struct FlowRow: Layout {
    var gap: CGFloat = Space.small
    var line: CGFloat = 0

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let spots = place(subviews, in: proposal.width ?? .infinity)
        return CGSize(width: spots.map { $0.maxX }.max() ?? 0, height: spots.map { $0.maxY }.max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, spot) in zip(subviews, place(subviews, in: bounds.width)) {
            view.place(at: CGPoint(x: bounds.minX + spot.minX, y: bounds.minY + spot.minY), proposal: ProposedViewSize(spot.size))
        }
    }

    private func place(_ views: Subviews, in width: CGFloat) -> [CGRect] {
        var (x, y, tall): (CGFloat, CGFloat, CGFloat) = (0, 0, 0)
        return views.map { view in
            var size = view.sizeThatFits(.unspecified)
            if size.width > width { size = view.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
            if x > 0, x + size.width > width { (x, y, tall) = (0, y + tall + line, 0) }
            defer { (x, tall) = (x + size.width + gap, max(tall, size.height)) }
            return CGRect(origin: CGPoint(x: x, y: y), size: size)
        }
    }
}
