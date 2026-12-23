import SwiftUI

/// 세로로 내려가는 단계. 번호와 가는 줄로 차례를 보인다.
struct StepsBlock: View {
    let steps: [Block.Step]
    @Environment(\.setting) private var setting

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(steps.indices, id: \.self) { i in
                StepRow(step: steps[i], number: i + 1, isLast: i == steps.count - 1)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct StepRow: View {
    let step: Block.Step
    let number: Int
    let isLast: Bool
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts

    private var ball: CGFloat { setting.line }

    var body: some View {
        HStack(alignment: .top, spacing: setting.em(0.8)) {
            Text(String(number))
                .font(setting.face(setting.small, .semibold).font.monospacedDigit())
                .foregroundStyle(isLast ? setting.look.paper : setting.look.ink)
                .frame(width: ball, height: ball)
                .background { Circle().fill(isLast ? setting.look.ink : setting.look.fill) }
            VStack(alignment: .leading, spacing: 0) {
                Text(setting.attributed(step.title, face: setting.face(setting.body, .semibold), tone: .ink, acts: acts)).line(setting.line, setting.text)
                if let more = step.more {
                    Text(setting.attributed(more, face: setting.face(setting.table), tone: .soft, acts: acts)).line(setting.tableLine, setting.face(setting.table))
                }
                ForEach(step.branches.indices, id: \.self) { i in branch(step.branches[i]) }
            }
            .padding(.bottom, isLast ? 0 : setting.em(1.1))
        }
        .background(alignment: .topLeading) {
            if !isLast { setting.look.line.frame(width: 1).padding(.top, ball + 4).padding(.bottom, 4).padding(.leading, ball / 2 - 0.5) }
        }
        .accessibilityElement(children: .combine)
    }

    private func branch(_ b: Block.Step) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: setting.em(0.45)) {
            Text(verbatim: "–").foregroundStyle(setting.look.faint).accessibilityHidden(true)
            Text(setting.attributed(b.title, face: setting.face(setting.table), acts: acts) + (b.more.map { AttributedString("  ") + setting.attributed($0, face: setting.face(setting.table), tone: .soft, acts: acts) } ?? AttributedString()))
                .line(setting.tableLine, setting.face(setting.table))
        }
        .font(setting.face(setting.table).font)
        .padding(.top, 3)
    }
}
