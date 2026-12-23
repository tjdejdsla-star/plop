#if os(iOS)
import AppIntents
import PlopDesign
import SwiftUI
import WidgetKit

/// "내 차례" 위젯. 맨 앞의 물음에 위젯에서 바로 답한다.
struct TurnFace: View {
    enum Size { case small, medium, large }
    let kept: Kept
    let size: Size
    @Environment(\.widgetRenderingMode) private var mode

    private var asks: [Glance.Ask] { kept.glance.asks }
    private var ink: Ink { Ink(mode) }

    var body: some View {
        if kept.trouble == .alone {
            kept.lonely
        } else if let first = asks.first {
            switch size {
            case .small: small(first)
            case .medium: card(first, lines: 2)
            case .large:
                // 글씨가 크면 잘리지 않게 줄부터 덜어 낸다
                ViewThatFits(in: .vertical) {
                    large(first, most: 4)
                    large(first, most: 3)
                    large(first, most: 2)
                    large(first, most: 1)
                }
            }
        } else {
            Quiet(words: say("내 차례가 없어요"), sub: kept.glance.works.isEmpty ? nil : say("\(kept.glance.works.count)개를 하고 있어요"), icon: .check)
        }
    }

    private func small(_ ask: Glance.Ask) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Heading(title: say("내 차례"), count: asks.count, isStale: kept.isStale)
            Text(ask.text.bound).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(4)
            Spacer(minLength: 0)
            whose(ask)
        }
        .accessibilityElement(children: .combine)
    }

    private func large(_ first: Glance.Ask, most: Int) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            card(first, lines: 3)
            if asks.count > 1 { ink.line.frame(height: 1) }
            ForEach(asks.dropFirst().prefix(most)) { row($0) }
            if asks.count > most + 1 { Text(say("\(asks.count - most - 1)개가 더 있어요")).type(.sub).foregroundStyle(ink.faint) }
            Spacer(minLength: 0)
        }
    }

    /// 물음 한 장. 단추까지.
    private func card(_ ask: Glance.Ask, lines: Int) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Heading(title: say("내 차례"), count: asks.count, isStale: kept.isStale)
            VStack(alignment: .leading, spacing: 3) {
                Text(ask.text.bound).type(.row, .semibold).foregroundStyle(ink.strong).lineLimit(lines)
                if let slip = slip(ask) {
                    Text(slip).type(.sub).foregroundStyle(ink.strong).lineLimit(2)
                } else {
                    whose(ask)
                }
            }
            .accessibilityElement(children: .combine)
            if size == .medium { Spacer(minLength: 0) }
            buttons(ask)
        }
    }

    /// 방금 누른 답이 가지 못했으면 그 까닭.
    private func slip(_ ask: Glance.Ask) -> String? { kept.slip.flatMap { $0.ask == ask.id ? $0.line : nil } }

    private func whose(_ ask: Glance.Ask) -> some View {
        HStack(spacing: 6) {
            if let ai = ask.ai { AIDot(ai: ai) }
            Text(ask.title).type(.sub).foregroundStyle(ink.faint).lineLimit(1)
        }
    }

    // MARK: 답하기

    private func buttons(_ ask: Glance.Ask) -> some View {
        HStack(spacing: 8) {
            if ask.check != nil {
                act(ask, "check", say("다 봤어요"), isBest: true)
            } else if ask.acts.isEmpty, let url = ask.place {
                Link(destination: url) { face(say("열어서 답하기"), isBest: true) }
            } else {
                ForEach(ask.acts) { act(ask, $0.id, $0.label, isBest: $0.isBest) }
            }
        }
    }

    private func act(_ ask: Glance.Ask, _ id: String, _ label: String, isBest: Bool) -> some View {
        Button(intent: AnswerIntent(ask: ask.id, act: id)) { face(label, isBest: isBest) }.buttonStyle(.plain)
    }

    private func face(_ label: String, isBest: Bool) -> some View {
        Text(label)
            .type(.sub, .semibold)
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .foregroundStyle(isBest && ink.isFull ? Tone.inverse : ink.strong)
            .padding(.horizontal, 8)
            .frame(maxWidth: .infinity, minHeight: 34)
            .background { if isBest { Capsule().fill(ink.isFull ? Tone.strong : .primary.opacity(0.3)) } else { Capsule().fill(ink.fill) } }
            .contentShape(Capsule())
    }

    // MARK: 나머지 줄

    private func row(_ ask: Glance.Ask) -> some View {
        HStack(spacing: 10) {
            if ask.check != nil {
                Button(intent: AnswerIntent(ask: ask.id, act: "check")) {
                    Circle().strokeBorder(ink.muted, lineWidth: 1.5).frame(width: 20, height: 20).frame(width: 32, height: 32).contentShape(.rect)
                }
                .buttonStyle(.plain)
                .padding(-6)
                .accessibilityLabel(say("다 봤어요"))
            } else {
                TurnDot().frame(width: 20)
            }
            if let url = ask.place {
                Link(destination: url) {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(ask.text.bound).type(.sub, .medium).foregroundStyle(ink.text).lineLimit(1)
                        Text(slip(ask) ?? ask.title).type(.sub).foregroundStyle(ink.faint).lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(.rect)
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }
}
#endif
