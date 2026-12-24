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
    @Environment(\.thud) private var thud

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(acts.enumerated()), id: \.element.id) { i, act in
                HStack(spacing: Space.small) {
                    Button { thud(); press(act) } label: { face(act, i) }.buttonStyle(ChoiceStyle())
                    if let job = act.job {
                        // 고르면 그 안이 바로 원본에 들어간다. 고르기 앞에 열어 볼 수 있어야 한다
                        Quiet(say("결과 보기"), .next) { go(.result(job)) }.accessibilityLabel(say("\(act.label)의 결과 보기")).padding(.trailing, 10)
                    }
                }
            }
        }
        .padding(.horizontal, -10)
        .padding(.top, 8)
    }

    private func face(_ act: Need.Act, _ i: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.small) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    Text(act.label).type(.value, .semibold).foregroundStyle(Tone.strong)
                    if act.isBest { Text(say("추천")).type(.sub).foregroundStyle(CardInk.mute).fixedSize() }
                }
                if let sub = act.sub { Text(sub).type(.aside).foregroundStyle(CardInk.mute) }
            }
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            if isMac, counts, i < 3 { Text("\(i + 1)").type(.tag, .medium).foregroundStyle(CardInk.mute).opacity(0.55) }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .frame(minHeight: 44)
        .contentShape(Rectangle())
    }
}

private struct ChoiceStyle: ButtonStyle {
    @State private var over = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(over || configuration.isPressed ? CardInk.fill : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .onHover { over = $0 }
    }
}

/// 카드 안에서 직접 쓰는 칸. 길면 다섯 줄까지 자란다.
struct WriteRow: View {
    let hint: String
    let send: (String) -> Void
    @State private var text = ""
    @Environment(\.thud) private var thud

    var body: some View {
        let isEmpty = text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        HStack(alignment: .bottom, spacing: Space.tight) {
            TextField(text: $text, prompt: Text(hint).foregroundStyle(Tone.hint), axis: .vertical) { Text(hint) }
                .textFieldStyle(.plain)
                .type(.plain)
                .foregroundStyle(Tone.strong)
                .lineLimit(1...5)
                .padding(.vertical, 10)
                .onSubmit { if isMac { run() } }
            Button(action: run) {
                Glyph(.send, 13, .semibold).foregroundStyle(isEmpty ? CardInk.dim : Tone.strong)
                    .frame(width: 36, height: 38)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(isEmpty)
            .accessibilityLabel(say("보내기"))
        }
        .padding(.leading, 13)
        .overlay { RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(CardInk.edge, lineWidth: 1).allowsHitTesting(false) }
    }

    private func run() {
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !said.isEmpty else { return }
        thud()
        send(said)
        text = ""
    }
}

/// 접어 둔 원래 명령이나 주소. 그 자리에서 펼치고, 길면 네 줄 높이 안에서 구른다.
struct ExactFold: View {
    let exact: Need.Exact
    @State private var open = false
    @Environment(\.unfold) private var unfold
    @State private var tall: CGFloat = 0
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        VStack(alignment: .leading, spacing: Space.tight) {
            Quiet(say("\(exact.name) 보기"), .down, isOpen: open) { unfold { open.toggle() } }
            if open { box }
        }
    }

    private var box: some View {
        let limit = 86 * TypeStep.sub.factor(textSize)
        return ScrollView {
            Text(exact.text)
                .type(.sub).monospaced()
                .foregroundStyle(CardInk.soft)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { tall = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(height: min(max(tall, 18), limit))
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .background(CardInk.fill, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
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
                Text(clash.text).type(.aside).foregroundStyle(CardInk.soft)
                if let sub = clash.sub { Text(sub).type(.aside).foregroundStyle(CardInk.mute) }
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
            if let place = need.place, place != need.line { Text(place).type(.plain).foregroundStyle(CardInk.soft).padding(.top, 5) }
            if let web = need.web { Quiet(need.placeLabel ?? say("열기"), .open) { open(web) } }
        }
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
