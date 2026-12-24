#if os(iOS)
import AppIntents
import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// 맨 앞의 물음에 위젯에서 바로 답하는 모습.
struct TurnReply: View {
    let kept: Kept
    let isLarge: Bool
    @Environment(\.widgetRenderingMode) private var mode

    private var asks: [Glance.Ask] { kept.glance.asks }
    private var ink: Ink { Ink(mode) }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Heading(title: say("내 차례"), count: asks.count, isStale: kept.isStale)
            if let first = asks.first {
                Text(first.text.bound).font(.system(size: 15, weight: .semibold)).tracking(-0.3).foregroundStyle(ink.strong).lineLimit(isLarge ? 3 : 2).padding(.top, 6)
                Text(slip(first) ?? first.title).font(.system(size: 12)).foregroundStyle(ink.faint).lineLimit(1).padding(.top, 3)
                Spacer(minLength: 8).frame(maxHeight: isLarge ? 14 : .infinity)
                buttons(first)
            }
            if isLarge {
                VStack(alignment: .leading, spacing: 9) { ForEach(asks.dropFirst().prefix(5)) { row($0) } }.padding(.top, 16)
                Spacer(minLength: 0)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    /// 방금 누른 답이 가지 못했으면 그 까닭.
    private func slip(_ ask: Glance.Ask) -> String? { kept.slip.flatMap { $0.ask == ask.id ? $0.line : nil } }

    private func row(_ ask: Glance.Ask) -> some View {
        HStack(spacing: 8) {
            Bead(kind: .mine)
            Text(ask.text.bound).font(.system(size: 13)).tracking(-0.2).foregroundStyle(ink.strong).lineLimit(1)
        }
    }

    private func buttons(_ ask: Glance.Ask) -> some View {
        HStack(spacing: 8) {
            if ask.check != nil {
                act(ask, Answer.check, say("다 봤어요"), isBest: true)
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
            .font(.system(size: 13, weight: .semibold))
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .foregroundStyle(isBest && ink.isFull ? Tone.inverse : ink.strong)
            .padding(.horizontal, 8)
            .frame(maxWidth: .infinity, minHeight: 34)
            .background { if isBest { Capsule().fill(ink.isFull ? Tone.strong : .primary.opacity(0.3)) } else { Capsule().fill(ink.fill) } }
            .contentShape(Capsule())
    }
}
#endif
