import SwiftUI

/// 개수. 내 차례는 개나리색, 그 밖은 조용한 숫자다. 0 이면 보이지 않는다.
public struct Badge: View {
    private let count: Int
    private let turn: Bool

    public init(_ count: Int, turn: Bool = false) {
        self.count = count
        self.turn = turn
    }

    public var body: some View {
        if count > 0 {
            Text(count > 99 ? "99+" : "\(count)")
                .type(.tag, .semibold)
                .foregroundStyle(turn ? Tone.turnInk : Tone.muted)
                .padding(.horizontal, 5)
                .frame(minWidth: 18, minHeight: 18)
                .background(turn ? Tone.turnFill : Tone.chosen, in: Capsule())
                .contentTransition(.numericText(value: Double(count)))
                .animation(Move.small, value: count)
        }
    }
}

/// 얼마나 했는지 아는 일의 고리. value 는 0 에서 1.
public struct ProgressRing: View {
    private let value: Double
    private let side: CGFloat

    public static let usual: CGFloat = pick(16, 20)

    public init(_ value: Double, side: CGFloat = ProgressRing.usual) {
        self.value = min(max(value, 0), 1)
        self.side = side
    }

    public var body: some View {
        let width = max(1.5, side * 0.11)
        ZStack {
            Circle().stroke(Tone.line, lineWidth: width)
            Circle().trim(from: 0, to: value)
                .stroke(Tone.strong, style: StrokeStyle(lineWidth: width, lineCap: .round))
                .rotationEffect(.degrees(-90))
        }
        .padding(width / 2)
        .frame(width: side, height: side)
        .animation(Move.small, value: value)
        .accessibilityElement()
        .accessibilityLabel(String(localized: "진행", bundle: .module))
        .accessibilityValue(Text(value, format: .percent.precision(.fractionLength(0))))
    }
}

/// 일의 단계. 끝난 칸은 짙고, 하는 칸은 반만 차서 숨 쉬고(물어보느라 섰으면 가만히), 남은 칸은 옅다.
public struct Steps: View {
    private let done: Int
    private let total: Int
    private let now: Now
    private let height: CGFloat

    /// 하는 칸의 모습.
    public enum Now: Sendable { case none, still, moving }

    public init(done: Int, of total: Int, now: Now = .none, height: CGFloat = 3) {
        self.done = done
        self.total = total
        self.now = now
        self.height = height
    }

    public var body: some View {
        HStack(spacing: height) {
            ForEach(0..<max(total, 1), id: \.self) { index in
                Capsule().fill(index < done ? Tone.strong : Tone.deep).overlay { if index == done, now != .none { half } }
            }
        }
        .frame(height: height)
        .animation(Move.small, value: done)
        .accessibilityElement()
        .accessibilityLabel(String(localized: "\(total)단계 가운데 \(done)단계 끝남", bundle: .module))
    }

    private var half: some View {
        GeometryReader { space in
            Group {
                if now == .moving { LoopMark(.breath(radius: height / 2, color: Shade.strong)) } else { Capsule().fill(Tone.strong) }
            }
            .frame(width: space.size.width / 2, height: height)
        }
    }
}
