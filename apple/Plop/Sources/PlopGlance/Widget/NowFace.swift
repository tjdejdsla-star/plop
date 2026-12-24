import PlopData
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
    /// 말할 사정이 있으면 일은 보이지 않는다.
    private var now: Glance.Work? { kept.problem == nil ? glance.now : nil }
    private var queue: [Glance.Work] { kept.problem == nil ? glance.queue : [] }
    private var ink: Ink { Ink(mode) }

    var body: some View {
        Group {
            switch size {
            case .small: column { lead(15, lines: 3) }
            case .medium: medium
            case .large: large
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func column(@ViewBuilder _ inside: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Heading(title: size == .small ? nil : now?.project, isStale: kept.isStale)
            inside()
        }
    }

    // MARK: 지금 하는 일

    private var title: String {
        if let problem = kept.problem { return problem }
        return now?.title ?? glance.ask?.text ?? say("쉬는 중")
    }

    private var caption: (words: String, dot: Bead.Kind?) {
        if let hint = kept.hint { return (hint, nil) }
        guard let now else {
            if glance.asks.count > 1 { return (say("내 차례 \(glance.asks.count)"), .mine) }
            if !glance.asks.isEmpty { return (say("내 차례예요"), .mine) }
            return (glance.failed > 0 ? say("멈춘 일이 \(glance.failed)개 있어요") : say("맡긴 일이 없어요"), nil)
        }
        if let ask = glance.ask { return (ask.text, .mine) }
        return (now.step?.title ?? now.now ?? say("작업 중"), now.ai.map { .ai($0) })
    }

    @ViewBuilder private func lead(_ side: CGFloat, lines: Int) -> some View {
        Spacer(minLength: 8)
        words(side, lines: lines)
        Spacer(minLength: 8)
        if let now { Walk(share: now.share).padding(.bottom, 7) }
        under
    }

    private func words(_ side: CGFloat, lines: Int) -> some View {
        Text(title.bound)
            .font(.system(size: side, weight: .semibold)).tracking(-0.35).lineSpacing(1)
            .foregroundStyle(ink.strong)
            .lineLimit(lines).minimumScaleFactor(0.9)
            .fixedSize(horizontal: false, vertical: true)
    }

    private var under: some View {
        let isMine = if case .mine? = caption.dot { true } else { false }
        return HStack(spacing: 6) {
            if let dot = caption.dot { Bead(kind: dot, side: 7) }
            Text(caption.words).font(.system(size: 12)).tracking(-0.15).foregroundStyle(isMine ? ink.strong : ink.faint).lineLimit(1)
        }
    }

    // MARK: 보통 크기

    @ViewBuilder private var medium: some View {
        if queue.isEmpty {
            column {
                HStack(alignment: .bottom, spacing: 14) {
                    VStack(alignment: .leading, spacing: 0) { lead(16, lines: 2) }.frame(maxWidth: .infinity, alignment: .leading)
                    WritePill()
                }
            }
        } else {
            HStack(alignment: .top, spacing: 14) {
                column { lead(16, lines: 2) }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                ink.line.frame(width: 1)
                VStack(alignment: .leading, spacing: 0) {
                    Text(say("다음")).label(ink).padding(.top, 3)
                    VStack(alignment: .leading, spacing: 6) { ForEach(queue.prefix(2)) { NextRow(name: $0.title, side: 12) } }.padding(.top, 7)
                    Spacer(minLength: 6)
                    write
                }
                .frame(width: 118)
                .frame(maxHeight: .infinity, alignment: .topLeading)
            }
        }
    }

    private var write: some View { WritePill().frame(maxWidth: .infinity, alignment: .trailing) }

    // MARK: 큰 크기

    /// 걸음도 다음 일도 없으면 가운데로 모은다.
    private var isSparse: Bool { kept.problem == nil && now?.steps.isEmpty != false && queue.isEmpty }

    private var large: some View {
        column {
            if isSparse {
                Spacer(minLength: 0)
                words(18, lines: 2)
                if let now { Walk(share: now.share).padding(.top, 11) }
                under.padding(.top, now == nil ? 6 : 8)
                Spacer(minLength: 0)
            } else {
                busy
                Spacer(minLength: 10)
            }
            write
        }
    }

    @ViewBuilder private var busy: some View {
        words(18, lines: 2).padding(.top, 10)
        if let now {
            Walk(share: now.share).padding(.top, 11)
            if now.steps.isEmpty { under.padding(.top, 8) } else { steps(now.steps).padding(.top, 13) }
        } else {
            under.padding(.top, 6)
        }
        // 걸음을 보이면 물음이 놓일 자리가 없어 줄로 내린다
        let ask = now?.steps.isEmpty == false ? glance.ask : nil
        if ask != nil || !queue.isEmpty {
            ink.line.frame(height: 1).padding(.top, 16)
            VStack(alignment: .leading, spacing: 9) {
                if let ask {
                    HStack(spacing: 8) {
                        Bead(kind: .mine)
                        Text(ask.text).font(.system(size: 13)).tracking(-0.2).foregroundStyle(ink.strong).lineLimit(1)
                    }
                }
                ForEach(queue.prefix(ask == nil ? 3 : 2)) { NextRow(name: $0.title, side: 13) }
            }
            .padding(.top, 12)
        }
    }

    /// 지금 하는 걸음을 앞에서 둘째에 둔 네 줄.
    private func steps(_ all: [Glance.Work.Step]) -> some View {
        let at = all.firstIndex { $0.state != .done } ?? all.count - 1
        let from = max(0, min(at - 1, all.count - 4))
        return VStack(alignment: .leading, spacing: 9) {
            ForEach(Array(all.enumerated().dropFirst(from).prefix(4)), id: \.offset) { _, step in StepRow(step: step, ai: now?.ai) }
        }
    }
}

/// 다음에 할 일 한 줄.
private struct NextRow: View {
    let name: String
    let side: CGFloat
    @Environment(\.widgetRenderingMode) private var mode

    var body: some View {
        HStack(spacing: side < 13 ? 6 : 8) {
            Bead(kind: .wait, side: side < 13 ? 6 : 8)
            Text(name).font(.system(size: side)).tracking(-0.15).foregroundStyle(Ink(mode).faint).lineLimit(1)
        }
    }
}

/// 걸음 한 줄. 지금 하는 것만 굵다.
private struct StepRow: View {
    let step: Glance.Work.Step
    let ai: AI?
    @Environment(\.widgetRenderingMode) private var mode

    private var dot: Bead.Kind {
        switch step.state {
        case .done, .failed: .done
        case .now: ai.map { .ai($0) } ?? .done
        case .mine: .mine
        case .ahead: .ahead
        }
    }

    var body: some View {
        let ink = Ink(mode)
        let isNow = step.state == .now || step.state == .mine
        HStack(spacing: 8) {
            Bead(kind: dot, side: isNow ? 8 : 7).frame(width: 8)
            Text(step.title).font(.system(size: 13, weight: isNow ? .semibold : .regular)).tracking(-0.2)
                .foregroundStyle(isNow ? ink.strong : step.state == .ahead ? ink.trace : ink.faint)
                .lineLimit(1)
        }
        .accessibilityElement(children: .combine)
    }
}
