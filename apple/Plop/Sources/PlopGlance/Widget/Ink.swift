import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// 위젯의 색. 홈 화면을 물들이거나 투명하게 두면 iOS 는 색을 버리고 짙기만 남긴다. 그때는 짙기로 층을 나눈다.
struct Ink {
    let isFull: Bool

    init(_ mode: WidgetRenderingMode) { isFull = mode == .fullColor }

    var strong: Color { isFull ? Tone.strong : .primary }
    var text: Color { isFull ? Tone.text : .primary.opacity(0.9) }
    var muted: Color { isFull ? Tone.muted : .primary.opacity(0.75) }
    var faint: Color { isFull ? Tone.faint : .primary.opacity(0.62) }
    var trace: Color { isFull ? Tone.trace : .primary.opacity(0.45) }
    var fill: Color { isFull ? Tone.fill : .primary.opacity(0.14) }
    var line: Color { isFull ? Tone.line : .primary.opacity(0.24) }
    var turn: Color { isFull ? Tone.turn : .primary }
    var turnFill: Color { isFull ? Tone.turnFill : .primary.opacity(0.24) }
    var turnInk: Color { isFull ? Tone.turnInk : .primary }
}

/// AI 하나를 나타내는 점. 색을 덜어 낸 모습에서는 속만 찬 점이다.
struct AIDot: View {
    let ai: AI
    var side: CGFloat = 8
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        if mode == .fullColor {
            EngineDot(Engine(ai.rawValue), side: side)
        } else {
            Circle().fill(Color.primary).frame(width: side, height: side).accessibilityElement().accessibilityLabel(ai.name)
        }
    }
}

/// 내 차례를 알리는 점.
struct TurnDot: View {
    var side: CGFloat = 8
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        Circle().fill(Ink(mode).turn).frame(width: side, height: side).widgetAccentable().accessibilityHidden(true)
    }
}

/// 내 차례의 수.
struct TurnCount: View {
    let count: Int
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        Text(count > 99 ? "99+" : "\(count)")
            .type(.tag, .semibold)
            .foregroundStyle(ink.turnInk)
            .padding(.horizontal, 6)
            .frame(minWidth: 20, minHeight: 20)
            .background(ink.turnFill, in: Capsule())
            .widgetAccentable()
            .accessibilityLabel(say("내 차례 \(count)개"))
    }
}

/// 걸음의 막대. 끝난 칸은 짙고, 하는 칸은 반쯤, 남은 칸은 옅다.
struct Walk: View {
    let steps: [Glance.Work.Step]
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        HStack(spacing: 3) {
            ForEach(steps.indices, id: \.self) { i in Capsule().fill(color(steps[i].state, ink)) }
        }
        .frame(height: 4)
        .accessibilityElement()
        .accessibilityLabel(say("\(steps.count)단계 가운데 \(steps.count { $0.state == .done })단계 끝남"))
    }

    private func color(_ state: Glance.Work.Step.State, _ ink: Ink) -> Color {
        switch state {
        case .done: ink.strong
        case .now, .mine, .failed: ink.trace
        case .ahead: ink.line
        }
    }
}

/// 위젯 맨 위의 이름표. 닿지 않아 조금 전 것을 보일 때는 그렇다고 적는다.
struct Heading: View {
    let title: String
    var count = 0
    var isStale = false
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        HStack(spacing: 6) {
            Text(title).type(.sub, .medium).foregroundStyle(ink.faint).lineLimit(1)
            Spacer(minLength: 0)
            if isStale { Text(say("조금 전")).type(.tag).foregroundStyle(ink.faint).lineLimit(1).accessibilityLabel(say("조금 전 모습이에요")) }
            if count > 0 { TurnCount(count: count) }
        }
        .frame(minHeight: 20)
    }
}

/// 쓰는 칸을 여는 알약.
struct WritePill: View {
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        if let url = Spot.write {
            Link(destination: url) {
                HStack(spacing: 6) {
                    Glyph(.write, 14)
                    Text(say("바로 쓰기")).type(.sub, .medium).lineLimit(1)
                }
                .foregroundStyle(ink.strong)
                .padding(.horizontal, 12)
                .frame(minHeight: 32)
                .background(ink.fill, in: Capsule())
                .contentShape(Capsule())
            }
            .accessibilityLabel(say("plop 에 쓰기"))
        }
    }
}

/// 아무것도 없거나 아직 이어지지 않았을 때.
struct Quiet: View {
    let words: String
    var sub: String?
    var icon = Icon.plop
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        VStack(alignment: .leading, spacing: 4) {
            Glyph(icon, 24).foregroundStyle(ink.strong).widgetAccentable()
            Spacer(minLength: 0)
            Text(words).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(2).minimumScaleFactor(0.85)
            if let sub { Text(sub).type(.sub).foregroundStyle(ink.faint).lineLimit(2).minimumScaleFactor(0.85) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}

/// 위젯이 여는 자리.
nonisolated enum Spot {
    static let write = URL(string: "plop://write")
    static let turns = URL(string: "plop://turns")
    static let home = URL(string: "plop://home")
    static let pair = URL(string: "plop://pair")
    static let record = URL(string: "plop://record")
}

extension Kept {
    nonisolated var isStale: Bool { trouble == .away }

    /// 위젯을 누르면 갈 곳. 내 차례가 먼저다.
    nonisolated var spot: URL? {
        if trouble == .alone { return Spot.pair }
        if !glance.asks.isEmpty { return Spot.turns }
        return glance.works.first?.place ?? Spot.write
    }

    /// 짝이 없을 때의 말.
    @ViewBuilder var lonely: some View {
        Quiet(words: say("컴퓨터를 이어 주세요"), sub: say("누르면 plop 앱에서 이어요"))
    }
}
