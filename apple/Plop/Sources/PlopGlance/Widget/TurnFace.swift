#if os(iOS)
import AppIntents
import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// "내 차례" 위젯. 물음은 앱에서 답하고, 확인만 하면 되는 것은 동그라미로 끝낸다.
struct TurnFace: View {
    enum Size { case small, medium, large }
    let kept: Kept
    let size: Size
    @Environment(\.widgetRenderingMode) private var mode

    private var asks: [Glance.Ask] { kept.glance.asks }
    private var ink: Ink { Ink(mode) }
    private var isWide: Bool { size != .small }

    var body: some View {
        if Novel.reply.isIn, isWide, kept.problem == nil, !asks.isEmpty {
            TurnReply(kept: kept, isLarge: size == .large)
        } else {
            VStack(alignment: .leading, spacing: 0) {
                Heading(title: say("내 차례"), count: kept.problem == nil ? asks.count : 0, isStale: kept.isStale)
                if let problem = kept.problem {
                    Quiet(problem)
                } else if asks.isEmpty {
                    Quiet(say("내 차례가 없어요"))
                } else {
                    // 다 들어가지 않으면 줄부터 덜어 낸다
                    ViewThatFits(in: .vertical) {
                        list(isWide ? 4 : 3)
                        list(isWide ? 3 : 2)
                        list(1)
                    }
                    .padding(.top, 11)
                    Spacer(minLength: 0)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }

    private func list(_ most: Int) -> some View {
        let ask = asks.first { $0.check == nil }
        return VStack(alignment: .leading, spacing: isWide ? 7 : 9) {
            if let ask, let url = Spot.turns { Link(destination: url) { row(ask) { Bead(kind: .mine).frame(width: 18, height: 17) } } }
            ForEach(asks.filter { $0.check != nil }.prefix(most - (ask == nil ? 0 : 1))) { check in row(check) { ring(check) } }
        }
    }

    private func row(_ ask: Glance.Ask, @ViewBuilder _ mark: () -> some View) -> some View {
        HStack(alignment: .top, spacing: 8) {
            mark()
            Text(ask.text.bound)
                .font(.system(size: 13)).tracking(-0.2).lineSpacing(1)
                .lineLimit(isWide ? 1 : 2)
                .multilineTextAlignment(.leading)
                .foregroundStyle(ink.strong)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func ring(_ ask: Glance.Ask) -> some View {
        Button(intent: AnswerIntent(ask: ask.id, act: Answer.check)) {
            Circle().strokeBorder(ink.faint, lineWidth: 1.5).frame(width: 18, height: 18).contentShape(Rectangle().inset(by: -6))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("\(ask.text) 끝냄"))
    }
}
#endif
