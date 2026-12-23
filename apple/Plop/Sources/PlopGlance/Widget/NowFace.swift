import PlopDesign
import SwiftUI
import WidgetKit

/// "지금" 위젯의 네모난 모습 셋.
struct NowFace: View {
    enum Size { case small, medium, large }
    let kept: Kept
    let size: Size
    @Environment(\.widgetRenderingMode) private var mode

    private var glance: Glance { kept.glance }
    private var ink: Ink { Ink(mode) }

    var body: some View {
        if kept.trouble == .alone {
            kept.lonely
        } else {
            switch size {
            case .small: lead(lines: 3)
            case .medium: medium
            case .large: large
            }
        }
    }

    // MARK: 지금 하는 일 하나

    @ViewBuilder private func lead(lines: Int) -> some View {
        if let work = glance.works.first {
            VStack(alignment: .leading, spacing: 6) {
                Heading(title: more(glance.works.count), count: glance.asks.count, isStale: kept.isStale)
                Text(work.title.bound).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(lines)
                Spacer(minLength: 0)
                if work.steps.count > 1 { Walk(steps: work.steps) }
                now(work, lines: 2)
            }
            .accessibilityElement(children: .combine)
        } else if let ask = glance.asks.first {
            VStack(alignment: .leading, spacing: 6) {
                Heading(title: say("내 차례"), count: glance.asks.count, isStale: kept.isStale)
                Text(ask.text.bound).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(lines + 1)
                Spacer(minLength: 0)
                Text(ask.title).type(.sub).foregroundStyle(ink.faint).lineLimit(1)
            }
            .accessibilityElement(children: .combine)
        } else {
            Quiet(words: say("쉬는 중"), sub: say("누르면 바로 써요"))
        }
    }

    private func more(_ count: Int) -> String { count > 1 ? say("하는 중 \(count)") : say("하는 중") }

    private func now(_ work: Glance.Work, lines: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if let ai = work.ai { AIDot(ai: ai) }
            Text(work.now ?? say("하는 중")).type(.sub).foregroundStyle(ink.faint).lineLimit(lines)
        }
    }

    // MARK: 보통 크기

    private var medium: some View {
        HStack(alignment: .top, spacing: Space.large) {
            place(lead(lines: 3), kept.glance.works.first?.place ?? kept.spot)
            VStack(alignment: .leading, spacing: 8) {
                rows(2)
                Spacer(minLength: 0)
                HStack {
                    Spacer(minLength: 0)
                    WritePill()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }

    @ViewBuilder private func place(_ inside: some View, _ url: URL?) -> some View {
        if let url { Link(destination: url) { inside.multilineTextAlignment(.leading).contentShape(.rect) } } else { inside }
    }

    // MARK: 큰 크기

    /// 글씨가 크면 잘리지 않게 줄부터 덜어 낸다.
    private var large: some View {
        let most = glance.works.isEmpty ? 5 : 3
        return ViewThatFits(in: .vertical) {
            large(most, hasSteps: true)
            large(most - 1, hasSteps: true)
            large(most - 1, hasSteps: false)
            large(1, hasSteps: false)
        }
    }

    private func large(_ most: Int, hasSteps: Bool) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            if let work = glance.works.first {
                place(
                    VStack(alignment: .leading, spacing: 8) {
                        Heading(title: more(glance.works.count), isStale: kept.isStale)
                        Text(work.title.bound).type(.head).foregroundStyle(ink.strong).lineLimit(2)
                        if work.steps.count > 1 { Walk(steps: work.steps) }
                        now(work, lines: 2)
                        if hasSteps, work.steps.count > 1 { steps(work.steps) }
                    }, work.place)
            } else {
                Quiet(words: say("쉬는 중"), sub: glance.asks.isEmpty ? say("누르면 바로 써요") : nil).frame(maxHeight: 84)
            }
            Spacer(minLength: 0)
            rows(most)
            HStack {
                Spacer(minLength: 0)
                WritePill()
            }
        }
    }

    /// 지금 하는 걸음을 가운데 둔 네 줄.
    private func steps(_ all: [Glance.Work.Step]) -> some View {
        let at = all.firstIndex { $0.state != .done } ?? all.count - 1
        let from = max(0, min(at - 1, all.count - 3))
        return VStack(alignment: .leading, spacing: 5) {
            ForEach(Array(all.enumerated().dropFirst(from).prefix(3)), id: \.offset) { _, step in
                HStack(spacing: 8) {
                    StepMark(state: step.state)
                    Text(step.title).type(.sub).foregroundStyle(step.state == .now ? ink.strong : ink.faint).lineLimit(1)
                }
            }
        }
    }

    // MARK: 물음과 다음

    @ViewBuilder private func rows(_ most: Int) -> some View {
        let asks = Array(glance.asks.prefix(glance.works.isEmpty && size == .medium ? 0 : max(1, most - 1)))
        let works = (Array(glance.works.dropFirst()) + glance.nexts).prefix(max(0, most - asks.count))
        if asks.isEmpty, works.isEmpty, size == .medium {
            Text(say("다음에 할 일이 없어요")).type(.sub).foregroundStyle(ink.faint).lineLimit(2)
        }
        ForEach(asks) { ask in row(ask.text, ask.title, ask.place) { TurnDot() } }
        ForEach(works) { work in
            row(work.title, work.now, work.place) { if let ai = work.ai { AIDot(ai: ai) } else { Circle().strokeBorder(ink.trace, lineWidth: 1.25).frame(width: 8, height: 8) } }
        }
    }

    private func row(_ title: String, _ sub: String?, _ url: URL?, @ViewBuilder _ dot: () -> some View) -> some View {
        place(
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                dot()
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).type(.sub, .medium).foregroundStyle(ink.text).lineLimit(1)
                    if let sub { Text(sub).type(.sub).foregroundStyle(ink.faint).lineLimit(1) }
                }
                Spacer(minLength: 0)
            }
            .accessibilityElement(children: .combine), url)
    }
}

/// 걸음 앞의 작은 표시.
struct StepMark: View {
    let state: Glance.Work.Step.State
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        let ink = Ink(mode)
        Group {
            switch state {
            case .done: Glyph(.check, 10, .semibold).foregroundStyle(ink.faint)
            case .now: Circle().fill(ink.strong).frame(width: 7, height: 7)
            case .mine: TurnDot(side: 7)
            case .failed: Glyph(.close, 10, .semibold).foregroundStyle(ink.strong)
            case .ahead: Circle().strokeBorder(ink.trace, lineWidth: 1.25).frame(width: 7, height: 7)
            }
        }
        .frame(width: 12, height: 12)
        .accessibilityHidden(true)
    }
}
