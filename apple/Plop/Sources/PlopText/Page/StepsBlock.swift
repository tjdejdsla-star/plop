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

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Text(verbatim: number < 10 ? "0\(number)" : "\(number)")
                .font(.system(size: setting.small - 0.5, weight: .semibold, design: .monospaced))
                .foregroundStyle(setting.look.faint)
                .frame(minWidth: 24, alignment: .trailing)
                .padding(.top, 2)
                .accessibilityLabel(Text(verbatim: "\(number)"))
            rail
            VStack(alignment: .leading, spacing: 3) {
                Text(words(step.title, 0, setting.face(setting.body - 0.5, .semibold), .ink))
                if let more = step.more { Text(words(more, 1, setting.face(setting.body - 2), .faint)).lineSpacing(3.5) }
                if !step.branches.isEmpty {
                    VStack(alignment: .leading, spacing: 8) { ForEach(step.branches.indices, id: \.self) { branch(at: $0) } }.padding(.top, 6)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .padding(.bottom, isLast ? 0 : setting.isTight ? 16 : 20)
        }
        .fixedSize(horizontal: false, vertical: true)
        .beacon(current.map(hits.contains) ?? false)
        .accessibilityElement(children: .combine)
    }

    private func words(_ text: Inline, _ place: Int, _ face: Face, _ tone: Tone) -> AttributedString {
        setting.attributed(text, face: face, tone: tone, acts: acts, hits: hits.filter { $0.place == first + place }, current: current)
    }

    /// 마지막 단계만 속이 찬 동그라미다.
    private var rail: some View {
        VStack(spacing: 3) {
            Circle().strokeBorder(setting.look.ink, lineWidth: isLast ? 4 : 1.5).frame(width: 8, height: 8).padding(.top, 6)
            if !isLast { setting.look.line.frame(width: 1).frame(maxHeight: .infinity) }
        }
        .frame(width: 14)
    }

    private func branch(at i: Int) -> some View {
        let b = step.branches[i], place = 2 + i * 2
        return VStack(alignment: .leading, spacing: 1.5) {
            Text(words(b.title, place, setting.face(setting.body - 1.5, .semibold), .ink))
            if let more = b.more { Text(words(more, place + 1, setting.face(setting.body - 2.5), .faint)).lineSpacing(3) }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.leading, 15)
        .background(alignment: .topLeading) {
            // 세로줄은 다음 갈래까지 이어지고, 마지막 갈래에서는 꺾이는 데까지만
            setting.look.line.frame(width: 1, height: i == step.branches.count - 1 ? 10 : nil).padding(.bottom, i == step.branches.count - 1 ? 0 : -8)
            setting.look.line.frame(width: 10, height: 1).padding(.top, 9.5)
        }
    }
}
