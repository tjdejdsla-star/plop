import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 서랍에 보이는 AI 마다의 사용량. 가장 많이 찬 한도 하나만 적고, 재지 못하는 AI 는 뺀다.
struct DrawerUse {
    struct Line: Identifiable {
        let id: String
        let ai: AI
        /// 0 에서 1. 재는 한도가 없으면 nil.
        let share: Double?
        let label: String
        let value: String?
        /// 화면 읽기가 읽을 말.
        let words: String
        /// 접혀 있을 때도 보인다: 앞의 셋과 거의 찬 것.
        var isUpFront = true
    }

    let lines: [Line]
    let meters: [Line]
    /// "더 보기" 뒤에 숨는 수.
    let hidden: Int

    init?(_ usage: Usage?) {
        guard let usage, !usage.isOff else { return nil }
        var lines = usage.plans.filter(\.isGood).compactMap(Self.line)
        guard !lines.isEmpty else { return nil }
        if lines.count > 4 {
            for i in lines.indices { lines[i].isUpFront = i < 3 || (lines[i].share ?? 0) >= 0.85 }
        }
        self.lines = lines
        meters = lines.filter { $0.share != nil }
        hidden = lines.count { !$0.isUpFront }
    }

    private static func line(_ plan: Usage.Plan) -> Line? {
        if let back = plan.restsUntil {
            let label = say("\(Moment.brief(back))에 새로")
            return Line(id: plan.id, ai: plan.ai, share: 1, label: label, value: nil, words: say("\(plan.name), 한도에 닿았어요, \(label)"))
        }
        let windows = plan.windows.filter { $0.group == nil }
        if let top = windows.max(by: { $0.share < $1.share }) {
            let all = windows.map { "\($0.name) \(percent($0.share))" }
            return Line(
                id: plan.id, ai: plan.ai, share: top.share, label: top.name, value: percent(top.share),
                words: ([plan.name] + all).joined(separator: ", "))
        }
        guard plan.kind == .key else { return nil }
        let label = plan.cost.map { say("이번 달 약 \($0.formatted(.currency(code: "USD")))") } ?? say("이번 달 \((plan.tokens ?? 0).formatted(.number.notation(.compactName))) 토큰")
        return Line(id: plan.id, ai: plan.ai, share: nil, label: label, value: nil, words: "\(plan.name), \(label)")
    }

    private static func percent(_ share: Double) -> String { "\(Int((share * 100).rounded()))%" }
}

/// 서랍 안의 AI 사용량. 접으면 머리줄에 막대만 남는다.
struct DrawerUsage: View {
    let use: DrawerUse
    @AppStorage("drawer.usage.shut") private var isShut = false
    @AppStorage("drawer.usage.all") private var isAll = false
    @Environment(\.go) private var go

    private static let fold = Animation.smooth(duration: 0.34)

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            head
            VStack(alignment: .leading, spacing: 0) {
                ForEach(use.lines) { line in if isAll || line.isUpFront { row(line) } }
                if use.hidden > 0 { more }
            }
            .padding(.bottom, Space.tight)
            .animation(.easeOut(duration: isShut ? 0.14 : 0.24).delay(isShut ? 0 : 0.08)) { $0.opacity(isShut ? 0 : 1).offset(y: isShut ? -6 : 0) }
            .fixedSize(horizontal: false, vertical: true)
            .frame(height: isShut ? 0 : nil, alignment: .top)
            .clipped()
            .allowsHitTesting(!isShut)
            .accessibilityHidden(isShut)
        }
        .padding(.top, 2)
        .padding(.leading, Space.tight)
        .padding(.trailing, 2)
        .lively(isShut)
        .lively(isAll)
        .feel([isShut, isAll])
    }

    private var head: some View {
        Button { withAnimation(Self.fold) { isShut.toggle() } } label: {
            HStack(spacing: 10) {
                Text(say("AI 사용량")).type(.sub, .medium).lineLimit(1).fixedSize()
                Spacer(minLength: 6)
                ViewThatFits(in: .horizontal) {
                    meters(26)
                    meters(12)
                    Text(say("AI \(use.meters.count)개")).type(.sub).lineLimit(1)
                    Color.clear.frame(width: 0, height: 0)
                }
                .opacity(isShut ? 1 : 0)
                .accessibilityHidden(true)
                Glyph(.next, 12, .semibold).frame(width: 14, height: 14).rotationEffect(.degrees(isShut ? 0 : 90))
            }
            .foregroundStyle(Tone.faint)
            .frame(minHeight: Extent.row)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(say("AI 사용량"))
        .accessibilityValue(isShut ? ([say("접힘")] + use.lines.map(\.words)).joined(separator: ", ") : say("펼침"))
    }

    private func meters(_ width: CGFloat) -> some View {
        HStack(spacing: width > 20 ? 12 : 7) {
            ForEach(use.meters) { line in
                HStack(spacing: 5) {
                    EngineDot(line.ai.dot, side: 8)
                    bar(line.share ?? 0).frame(width: width)
                }
            }
        }
        .fixedSize()
    }

    private func bar(_ share: Double) -> some View {
        Capsule().fill(Tone.edge)
            .overlay { Capsule().fill(Tone.muted).scaleEffect(x: share, anchor: .leading) }
            .frame(height: 2)
            .animation(.smooth(duration: 0.38), value: share)
    }

    private func row(_ line: DrawerUse.Line) -> some View {
        Button { go(.settings(.usage)) } label: {
            HStack(spacing: 10) {
                EngineDot(line.ai.dot, side: 8)
                if let share = line.share { bar(share) } else { Spacer(minLength: 0) }
                HStack(alignment: .firstTextBaseline, spacing: 4) {
                    Text(line.label).type(.sub).foregroundStyle(Tone.faint)
                    if let value = line.value { Text(value).type(.sub, .semibold).monospacedDigit().foregroundStyle(Tone.strong).fixedSize() }
                }
                .lineLimit(1)
                .minimumScaleFactor(0.82)
                .frame(minWidth: 86, alignment: .trailing)
                .layoutPriority(1)
            }
            .frame(minHeight: 30)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(line.words)
        .accessibilityHint(say("사용량 보기"))
    }

    private var more: some View {
        Button { withAnimation(Self.fold) { isAll.toggle() } } label: {
            Text(isAll ? say("접기") : say("AI \(use.hidden)개 더 보기")).type(.sub).foregroundStyle(Tone.faint)
                .padding(.leading, 18)
                .frame(maxWidth: .infinity, minHeight: 30, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
