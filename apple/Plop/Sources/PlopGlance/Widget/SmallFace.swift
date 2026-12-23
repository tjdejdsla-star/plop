#if os(iOS)
import PlopDesign
import SwiftUI
import WidgetKit

/// 잠금 화면의 동그라미, 네모, 한 줄.
struct RoundFace: View {
    let kept: Kept

    var body: some View {
        let glance = kept.glance
        ZStack {
            AccessoryWidgetBackground()
            if let share = glance.works.first?.share {
                Circle().trim(from: 0, to: share).stroke(.primary, style: StrokeStyle(lineWidth: 4, lineCap: .round)).rotationEffect(.degrees(-90)).padding(2)
            } else if !glance.works.isEmpty {
                Circle().stroke(.primary.opacity(0.5), lineWidth: 4).padding(2)
            }
            if !glance.asks.isEmpty {
                Text("\(glance.asks.count)").font(.system(size: 24, weight: .semibold)).monospacedDigit().minimumScaleFactor(0.6).padding(10)
            } else {
                Glyph(glance.works.isEmpty ? .write : .plop, 21, .medium)
            }
        }
        .widgetAccentable()
        .accessibilityElement()
        .accessibilityLabel(kept.words)
    }
}

struct BarFace: View {
    let kept: Kept

    var body: some View {
        let glance = kept.glance
        VStack(alignment: .leading, spacing: 3) {
            if kept.trouble == .alone {
                line(say("컴퓨터를 이어 주세요"))
            } else if let ask = glance.asks.first {
                HStack(spacing: 5) {
                    Circle().frame(width: 7, height: 7).widgetAccentable()
                    line(glance.asks.count > 1 ? say("내 차례 \(glance.asks.count)") : say("내 차례"))
                }
                Text(ask.text.bound).font(.system(size: 14)).lineLimit(2)
            } else if let work = glance.works.first {
                line(work.title)
                if let share = work.share { ProgressView(value: share).progressViewStyle(.linear).tint(.primary) }
                Text(work.now ?? say("하는 중")).font(.system(size: 14)).foregroundStyle(.secondary).lineLimit(work.share == nil ? 2 : 1)
            } else {
                line(say("쉬는 중"))
                Text(say("누르면 바로 써요")).font(.system(size: 14)).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private func line(_ text: String) -> some View { Text(text).font(.system(size: 15, weight: .semibold)).lineLimit(1) }
}

struct LineFace: View {
    let kept: Kept

    var body: some View {
        Label { Text(kept.words) } icon: { Image(systemName: kept.glance.asks.isEmpty ? "drop.fill" : "circle.inset.filled") }
    }
}

extension Kept {
    /// 한 줄로 말한 지금.
    var words: String {
        if trouble == .alone { return say("컴퓨터를 이어 주세요") }
        if !glance.asks.isEmpty { return say("내 차례 \(glance.asks.count)") }
        return glance.works.first?.title ?? say("쉬는 중")
    }
}
#endif
