#if os(iOS)
import AppIntents
import PlopDesign
import SwiftUI
import WidgetKit

/// 잠금 화면의 실시간 현황.
struct DoingFace: View {
    let state: DoingState
    let isStale: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                DoingMark(state: state, side: 14)
                Text(state.head(isStale)).font(.system(size: 13, weight: .medium)).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: 0)
                if state.steps > 1, state.phase == .working { Text("\(min(state.done + 1, state.steps))/\(state.steps)").font(.system(size: 13, weight: .medium)).monospacedDigit().foregroundStyle(.secondary) }
            }
            Text(state.title.bound).font(.system(size: 17, weight: .semibold)).lineLimit(2)
            DoingDetail(state: state, isStale: isStale)
        }
        .padding(16)
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .accessibilityElement(children: .contain)
    }
}

/// 이름 아래: 막대와 지금 걸음, 내 차례면 단추.
struct DoingDetail: View {
    let state: DoingState
    let isStale: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if state.phase == .working, state.steps > 1 {
                HStack(spacing: 3) {
                    ForEach(0..<min(state.steps, 12), id: \.self) { i in Capsule().fill(.white.opacity(i < state.done ? 1 : i == state.done ? 0.5 : 0.2)) }
                }
                .frame(height: 4)
                .accessibilityHidden(true)
            }
            if isStale {
                line(say("열면 지금 모습을 봐요"))
            } else if let text = state.line {
                HStack(spacing: 6) {
                    if let ai = state.ai { EngineDot(Engine(ai.rawValue), side: 7) }
                    line(text)
                }
            }
            if state.phase == .asking, !isStale, let ask = state.ask, !state.acts.isEmpty {
                HStack(spacing: 8) { ForEach(state.acts) { button($0, ask) } }
            }
        }
    }

    private func line(_ text: String) -> some View { Text(text).font(.system(size: 14)).foregroundStyle(.secondary).lineLimit(1) }

    private func button(_ act: DoingState.Act, _ ask: String) -> some View {
        Button(intent: LiveAnswerIntent(ask: ask, act: act.id)) {
            Text(act.label)
                .font(.system(size: 14, weight: .semibold))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .foregroundStyle(act.isBest ? .black : .white)
                .frame(maxWidth: .infinity, minHeight: 36)
                .background(act.isBest ? AnyShapeStyle(.white) : AnyShapeStyle(.white.opacity(0.18)), in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
}

/// 상태를 나타내는 작은 표시: 내 차례의 개나리 점, 끝남의 체크, 하는 중의 물방울.
struct DoingMark: View {
    let state: DoingState
    var side: CGFloat = 16

    var body: some View {
        switch state.phase {
        case .asking: Circle().fill(Tone.turnFill).frame(width: side * 0.7, height: side * 0.7).frame(width: side, height: side)
        case .done: Glyph(.check, side * 0.85, .semibold)
        case .working: Glyph(.plop, side)
        }
    }
}

extension DoingState {
    func head(_ isStale: Bool) -> String {
        if let tally, phase != .done { return tally }
        return isStale && phase == .working ? say("조금 전까지 하는 중") : word
    }

    var word: String {
        switch phase {
        case .working: say("하는 중")
        case .asking: say("내 차례")
        case .done: say("끝났어요")
        }
    }

    /// 다이내믹 아일랜드의 오른쪽 한마디.
    var short: String {
        switch phase {
        case .asking: "\(max(turns, 1))"
        case .done: say("끝")
        case .working: steps > 1 ? "\(min(done + 1, steps))/\(steps)" : ""
        }
    }

    var spot: URL? { phase == .asking ? Spot.turns : phase == .done ? Spot.record : Spot.home }
}

public struct DoingWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        ActivityConfiguration(for: Doing.self) { context in
            DoingFace(state: context.state, isStale: context.isStale)
                .activityBackgroundTint(.black.opacity(0.9))
                .activitySystemActionForegroundColor(.white)
                .widgetURL(context.state.spot)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    HStack(spacing: 6) {
                        DoingMark(state: context.state, side: 16)
                        Text(context.state.word).font(.system(size: 13, weight: .medium)).foregroundStyle(.secondary).lineLimit(1).fixedSize()
                    }
                    .frame(minHeight: 20)
                    .padding(.leading, 4)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Text(context.state.short).font(.system(size: 14, weight: .medium)).monospacedDigit().foregroundStyle(.secondary).frame(minHeight: 20).padding(.trailing, 4)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(context.state.title.bound).font(.system(size: 16, weight: .semibold)).lineLimit(1)
                        DoingDetail(state: context.state, isStale: context.isStale)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 4)
                }
            } compactLeading: {
                DoingMark(state: context.state, side: 18).padding(.leading, 2)
            } compactTrailing: {
                Text(context.state.short).font(.system(size: 14, weight: .semibold)).monospacedDigit()
            } minimal: {
                DoingMark(state: context.state, side: 18)
            }
            .widgetURL(context.state.spot)
        }
    }
}
#endif
