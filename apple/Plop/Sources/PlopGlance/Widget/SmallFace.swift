#if os(iOS)
import PlopData
import PlopDesign
import SwiftUI
import WidgetKit

/// 잠금 화면의 동그라미. 얼마나 했는지는 고리로, 내 차례는 수로 보인다.
struct RoundFace: View {
    let kept: Kept

    var body: some View {
        let glance = kept.glance
        let isIdle = glance.now == nil && glance.asks.isEmpty && kept.problem == nil
        ZStack {
            AccessoryWidgetBackground()
            if isIdle {
                Glyph(.write, 20, .medium)
            } else {
                Circle().stroke(.primary.opacity(0.25), lineWidth: 4.5).padding(4)
                Circle().trim(from: 0, to: glance.now?.share ?? 0).stroke(.primary, style: StrokeStyle(lineWidth: 4.5, lineCap: .round)).rotationEffect(.degrees(-90)).padding(4)
                if glance.asks.isEmpty { Glyph(.plop, 24) } else { Text(String(glance.asks.count)).font(.system(size: 22, weight: .semibold)).monospacedDigit() }
            }
        }
        .accessibilityElement()
        .accessibilityLabel(isIdle ? say("plop 에 쓰기") : !glance.asks.isEmpty ? say("내 차례 \(glance.asks.count)개") : glance.now?.title ?? "plop")
    }
}

/// 잠금 화면의 네모.
struct BarFace: View {
    let kept: Kept

    var body: some View {
        let glance = kept.glance, now = kept.problem == nil ? glance.now : nil
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 4) {
                Glyph(.plop, 11)
                Text(kept.problem ?? now?.title ?? glance.ask?.text ?? say("쉬는 중")).font(.system(size: 14, weight: .semibold)).tracking(-0.2).lineLimit(1)
            }
            if let now {
                Walk(share: now.share).padding(.vertical, 2)
                // 막힌 일은 아래에 내 차례의 수가 나온다
                if glance.stuck == nil { Text(now.step?.title ?? now.now ?? say("작업 중")).font(.system(size: 12)).lineLimit(1) }
            }
            if let hint = kept.hint ?? count(glance) ?? (now == nil ? say("맡긴 일이 없어요") : nil) {
                Text(hint).font(.system(size: 12)).monospacedDigit().foregroundStyle(.secondary).lineLimit(1)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private func count(_ glance: Glance) -> String? { glance.asks.isEmpty ? nil : say("내 차례 \(glance.asks.count)") }
}

/// 잠금 화면의 시계 위 한 줄.
struct LineFace: View {
    let kept: Kept

    var body: some View {
        if let problem = kept.problem {
            Text(problem)
        } else if !kept.glance.asks.isEmpty {
            Text(say("plop 내 차례 \(kept.glance.asks.count)"))
        } else {
            Text(kept.glance.now?.title ?? say("plop 쉬는 중"))
        }
    }
}
#endif
