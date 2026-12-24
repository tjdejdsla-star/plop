#if os(iOS)
import ActivityKit
import AppIntents
import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// 잠금 화면의 실시간 현황.
struct DoingFace: View {
    let state: DoingState
    let isStale: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Glyph(.plop, 16).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
                DoingTitle(state: state)
                Spacer(minLength: 8)
                DoingMark(state: state, side: 8)
            }
            DoingDetail(state: state, isStale: isStale).padding(.leading, 26)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 16)
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .opacity(isStale ? 0.6 : 1)
        .accessibilityElement(children: Novel.reply.isIn ? .contain : .ignore)
        .accessibilityLabel(state.words)
    }
}

struct DoingTitle: View {
    let state: DoingState

    var body: some View {
        Text(state.title.bound).font(.system(size: 15, weight: .semibold)).tracking(-0.2).lineLimit(state.phase == .asking ? 2 : 1)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// 이름 아래: 지금 걸음과 다른 일의 수, 막대.
struct DoingDetail: View {
    let state: DoingState
    let isStale: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 6) {
                Text(state.under(isStale)).font(.system(size: 13)).foregroundStyle(.white.opacity(0.66)).lineLimit(1)
                Spacer(minLength: 6)
                if let tally = state.tally { Text(tally).font(.system(size: 12)).monospacedDigit().foregroundStyle(.white.opacity(0.45)).lineLimit(1).fixedSize() }
            }
            if state.phase == .working, state.steps > 1 { bar }
            if Novel.reply.isIn, state.phase == .asking, !isStale, let ask = state.ask, !state.acts.isEmpty {
                HStack(spacing: 8) { ForEach(state.acts) { button($0, ask) } }
            }
        }
    }

    private var bar: some View {
        GeometryReader { room in
            Capsule().fill(.white.opacity(0.16))
            Capsule().fill(.white.opacity(0.85)).frame(width: max(6, room.size.width * state.share))
        }
        .frame(height: 3)
    }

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

/// 상태를 나타내는 작은 점: 내 차례의 개나리, 하는 AI 의 색, 끝난 흰 점.
struct DoingMark: View {
    let state: DoingState
    let side: CGFloat

    var body: some View {
        Group {
            switch (state.phase, state.ai) {
            case (.asking, _): Circle().fill(Tone.turn)
            case (.working, let ai?): EngineDot(Engine(ai.rawValue), side: side)
            default: Circle().fill(.white)
            }
        }
        .frame(width: side, height: side)
        .environment(\.colorScheme, .dark)
        .accessibilityElement()
        .accessibilityLabel(state.word)
    }
}

extension DoingState {
    var word: String {
        switch phase {
        case .working: say("하는 중")
        case .asking: say("내 차례예요")
        case .done: say("끝났어요")
        }
    }

    /// 이름 아래 한 줄.
    func under(_ isStale: Bool) -> String {
        if isStale { return say("열면 지금 상태를 다시 봐요") }
        return switch phase {
        case .working: line ?? word
        case .asking: line.map { say("내 차례 · \($0)") } ?? word
        case .done: word
        }
    }

    /// 화면 읽기가 말하는 전부.
    var words: String {
        let turn = phase == .working && turns > 0 ? say("내 차례 \(turns)개") : nil
        return [word, title, phase == .done ? nil : line, turn].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: ", ")
    }

    var spot: URL? { phase == .asking || turns > 0 ? Spot.turns : Spot.home }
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
                DynamicIslandExpandedRegion(.leading) { Glyph(.plop, 18).foregroundStyle(.white).padding(.leading, 6).padding(.top, 4) }
                DynamicIslandExpandedRegion(.trailing) { DoingMark(state: context.state, side: 8).padding(.trailing, 8).padding(.top, 9) }
                DynamicIslandExpandedRegion(.center) {
                    DoingTitle(state: context.state).foregroundStyle(.white).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 4)
                        .accessibilityLabel(context.state.words)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    DoingDetail(state: context.state, isStale: context.isStale).padding(.horizontal, 8).padding(.bottom, 6)
                }
            } compactLeading: {
                Glyph(.plop, 15).foregroundStyle(.white).padding(.leading, 2)
            } compactTrailing: {
                DoingMark(state: context.state, side: 8).padding(.trailing, 3)
            } minimal: {
                if context.state.phase == .asking { DoingMark(state: context.state, side: 9) } else { Glyph(.plop, 13).foregroundStyle(.white) }
            }
            .widgetURL(context.state.spot)
            .keylineTint(.white.opacity(0.35))
        }
    }
}
#endif
