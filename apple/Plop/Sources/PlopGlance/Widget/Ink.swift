import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// 위젯의 색. 홈 화면을 물들이거나 투명하게 두면 iOS 는 색을 버리고 짙기만 남긴다. 그때는 짙기로 층을 나눈다.
struct Ink {
    let isFull: Bool

    init(_ mode: WidgetRenderingMode) { isFull = mode == .fullColor }

    var strong: Color { isFull ? Tone.strong : .primary }
    var muted: Color { isFull ? Tone.muted : .primary.opacity(0.75) }
    var faint: Color { isFull ? Tone.faint : .primary.opacity(0.62) }
    var trace: Color { isFull ? Tone.trace : .primary.opacity(0.45) }
    var fill: Color { isFull ? Tone.fill : .primary.opacity(0.14) }
    var line: Color { isFull ? Tone.line : .primary.opacity(0.24) }
}

/// 위젯의 작은 점.
struct Bead: View {
    enum Kind { case mine, ai(AI), wait, done, ahead }
    let kind: Kind
    var side: CGFloat = 8
    @Environment(\.widgetRenderingMode) private var mode
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let ink = Ink(mode)
        Group {
            switch kind {
            case .mine:
                // 흰 바탕의 노란 점은 가장자리가 흐려 얇은 테를 두른다
                Circle().fill(ink.isFull ? Tone.turn : .primary)
                    .overlay { if ink.isFull, scheme == .light { Circle().strokeBorder(Color(red: 0.47, green: 0.33, blue: 0).opacity(0.28), lineWidth: 0.5) } }
            case .ai(let ai): if ink.isFull { EngineDot(Engine(ai.rawValue), side: side) } else { Circle().fill(.primary) }
            case .wait: Circle().fill(ink.trace)
            case .done: Circle().fill(ink.strong).padding(1)
            case .ahead: Circle().strokeBorder(ink.trace, lineWidth: 1.2).padding(1)
            }
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }
}

extension Text {
    /// 위젯의 이름표: "결과", "다음", 개수.
    func label(_ ink: Ink) -> some View { font(.system(size: 11.5, weight: .medium)).tracking(-0.1).foregroundStyle(ink.faint).lineLimit(1) }
}

/// 위젯 맨 위: 로고, 이름표, 개수. 닿지 않아 조금 전 것을 보일 때는 끊긴 그림이 붙는다.
struct Heading: View {
    var title: String?
    var count = 0
    var isStale = false
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        HStack(spacing: 6) {
            Glyph(.plop, 15).foregroundStyle(ink.strong)
            if let title, !title.isEmpty { Text(title).label(ink) }
            Spacer(minLength: 4)
            if isStale {
                Image(systemName: "wifi.slash").font(.system(size: 10, weight: .medium)).foregroundStyle(ink.trace)
                    .accessibilityLabel(say("지금은 닿지 않아 조금 전 내용이에요"))
            }
            if count > 0 { Text(String(count)).monospacedDigit().label(ink).fixedSize() }
        }
        .frame(minHeight: 20)
    }
}

/// 얼마나 했는지 보이는 가는 막대.
struct Walk: View {
    let share: Double
    private let height: CGFloat = 3

    var body: some View {
        GeometryReader { room in
            Capsule().fill(.primary.opacity(0.13))
            Capsule().fill(.primary).frame(width: max(height * 2, room.size.width * min(max(share, 0), 1)))
        }
        .frame(height: height)
        .accessibilityElement()
        .accessibilityLabel(say("진행 \(Int((share * 100).rounded()))퍼센트"))
    }
}

/// 쓰는 칸을 여는 알약.
struct WritePill: View {
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        if let url = Spot.write {
            Link(destination: url) {
                Text(say("쓰기")).font(.system(size: 12.5, weight: .semibold)).lineLimit(1)
                    .foregroundStyle(ink.strong)
                    .padding(.horizontal, 15)
                    .padding(.vertical, 7)
                    .background { if ink.isFull { Capsule().fill(ink.fill) } else { Capsule().strokeBorder(.primary, lineWidth: 1) } }
            }
            .accessibilityLabel(say("plop 에 쓰기"))
        }
    }
}

/// 아무것도 없을 때 가운데 놓이는 한마디.
struct Quiet: View {
    let words: String
    @Environment(\.widgetRenderingMode) private var mode

    init(_ words: String) { self.words = words }

    var body: some View {
        Text(words).font(.system(size: 14, weight: .medium)).foregroundStyle(Ink(mode).faint).multilineTextAlignment(.center)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
