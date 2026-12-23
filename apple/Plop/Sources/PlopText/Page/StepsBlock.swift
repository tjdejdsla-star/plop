import SwiftUI

/// 세로로 내려가는 단계. 번호와 가는 줄로 차례를 보인다.
struct StepsBlock: View {
    let steps: [Block.Step]
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    @Environment(\.setting) private var setting

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(steps.indices, id: \.self) { i in
                let first = steps[..<i].reduce(0) { $0 + $1.places }
                StepRow(step: steps[i], number: i + 1, isLast: i == steps.count - 1, first: first, hits: hits.filter { (first..<first + steps[i].places).contains($0.place) }, current: current)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

nonisolated extension Block.Step {
    /// 찾기가 훑는 차례: 제목, 설명, 그리고 갈래마다 제목과 설명.
    var texts: [Inline] { [title, more ?? Inline()] + branches.flatMap { [$0.title, $0.more ?? Inline()] } }
    var places: Int { 2 + branches.count * 2 }
}

private struct StepRow: View {
    let step: Block.Step
    let number: Int
    let isLast: Bool
    /// 이 단계의 제목이 찾기에서 몇 번째 글인가
    let first: Int
    let hits: [Finder.Hit]
    let current: Finder.Hit?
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
                Text(words(step.title, 0, setting.face(setting.body, .semibold), .ink)).line(setting.line, setting.text)
                if let more = step.more {
                    Text(words(more, 1, setting.face(setting.table), .soft)).line(setting.tableLine, setting.face(setting.table))
                }
                ForEach(step.branches.indices, id: \.self) { i in branch(step.branches[i], 2 + i * 2) }
            }
            .padding(.bottom, isLast ? 0 : setting.em(1.1))
        }
        .background(alignment: .topLeading) {
            if !isLast { setting.look.line.frame(width: 1).padding(.top, ball + 4).padding(.bottom, 4).padding(.leading, ball / 2 - 0.5) }
        }
        .beacon(current.map(hits.contains) ?? false)
        .accessibilityElement(children: .combine)
    }

    private func words(_ text: Inline, _ place: Int, _ face: Face, _ tone: Tone) -> AttributedString {
        setting.attributed(text, face: face, tone: tone, acts: acts, hits: hits.filter { $0.place == first + place }, current: current)
    }

    private func branch(_ b: Block.Step, _ place: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: setting.em(0.45)) {
            Text(verbatim: "–").foregroundStyle(setting.look.faint).accessibilityHidden(true)
            Text(words(b.title, place, setting.face(setting.table), .text) + (b.more.map { AttributedString("  ") + words($0, place + 1, setting.face(setting.table), .soft) } ?? AttributedString()))
                .line(setting.tableLine, setting.face(setting.table))
        }
        .font(setting.face(setting.table).font)
        .padding(.top, 3)
    }
}
