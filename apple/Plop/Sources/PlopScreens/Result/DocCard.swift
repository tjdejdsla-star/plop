import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 카드 안의 글. 제목과 앞의 몇 덩이만 보이고, 누르면 온 글을 연다.
struct DocCard: View {
    let show: Show
    let media: Media
    @State private var writing: Writing?
    @State private var isTried = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18, style: .continuous)
        Button { go(.show(show)) } label: {
            VStack(alignment: .leading, spacing: 12) {
                HStack(spacing: 7) {
                    Glyph(.text, 13)
                    Text(say("문서"))
                    Spacer(minLength: Space.small)
                    Text(say("전체 읽기"))
                    Glyph(.widen, 13)
                }
                .type(.sub, .medium)
                .foregroundStyle(CardInk.soft)
                Text(title).type(pick(19, 17), .semibold).lineSpacing(3).foregroundStyle(Tone.strong).lineLimit(2)
                if let writing {
                    ForEach(opening(writing)) { block in
                        BlockLine(block: block, lines: pick(4, 3)).fixedSize(horizontal: false, vertical: true)
                    }
                } else if !isTried {
                    ProgressView().controlSize(.small)
                }
            }
            .multilineTextAlignment(.leading)
            .padding(pick(20, 16))
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Tone.card, in: shape)
            .overlay { shape.strokeBorder(CardInk.line, lineWidth: 1) }
            .contentShape(shape)
        }
        .buttonStyle(DimStyle())
        .accessibilityHint(say("전체 문서 열기"))
        .task(id: media) {
            if let bytes = try? await plop.media.data(media.writing) { writing = await Writing.open(bytes) }
            isTried = true
        }
    }

    private var title: String { writing?.title ?? show.caption ?? show.name ?? say("글 보기") }

    /// 접힌 것과 그림, 제목을 되풀이하는 줄은 뺀 앞부분.
    private func opening(_ writing: Writing) -> [Block] {
        let some = writing.blocks.lazy.filter { block in
            if case .picture = block.body { return false }
            return block.under == nil && !block.plain.isEmpty && block.plain != title
        }
        return Array(some.prefix(pick(3, 2)))
    }
}

/// 글 한 덩이를 몇 줄로 줄여 보인 것. 카드 안이라 펴거나 굴리지 않는다.
private struct BlockLine: View {
    let block: Block
    let lines: Int

    var body: some View {
        switch block.body {
        case .heading(let head): Text(head.text.plain).type(head.level <= 1 ? 17 : 15.5, .semibold).foregroundStyle(Tone.strong).lineLimit(lines)
        case .item(let mark, let text): item(mark, text.plain)
        case .callout(let note): callout(note)
        case .steps(let steps): list(steps)
        case .code(let code): Text(code.text).font(.system(size: 12.5, design: .monospaced)).foregroundStyle(CardInk.soft).lineLimit(lines)
        case .table(let table): sheet(table)
        case .paragraph where block.quote > 0:
            words(block.plain).foregroundStyle(CardInk.mute).padding(.leading, 10).overlay(alignment: .leading) { bar(CardInk.line, 1.5) }
        case .rule, .picture: EmptyView()
        case .paragraph, .math, .chart: words(block.plain, leading: pick(4, 6)).foregroundStyle(CardInk.soft)
        }
    }

    /// 줄 사이는 이어지는 글에만 둔다.
    private func words(_ text: String, leading: CGFloat = 0) -> some View {
        Text(text).lineSpacing(leading).type(.value, .regular).lineLimit(lines)
    }

    private func bar(_ ink: Color, _ width: CGFloat) -> some View { Rectangle().fill(ink).frame(width: width) }

    private func item(_ mark: Block.Mark, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(verbatim: sign(mark)).type(.value, .regular).foregroundStyle(CardInk.mute)
            words(text).foregroundStyle(CardInk.soft)
        }
        .padding(.leading, CGFloat(max(0, block.depth - 1)) * 14)
    }

    private func sign(_ mark: Block.Mark) -> String {
        switch mark {
        case .dot: "·"
        case .number(let n): "\(n)."
        case .check(let isDone): isDone ? "☑" : "☐"
        }
    }

    private func callout(_ note: Block.Callout) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            if let label = note.label { Text(label).type(11, .bold).foregroundStyle(note.kind == .key ? Tone.strong : CardInk.mute) }
            words(note.text.plain).foregroundStyle(CardInk.soft)
        }
        .padding(.leading, 12)
        .overlay(alignment: .leading) { bar(note.kind == .key ? Tone.strong : CardInk.line, 2) }
    }

    private func list(_ steps: [Block.Step]) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(Array(steps.prefix(4).enumerated()), id: \.offset) { place, step in
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(verbatim: String(format: "%02d", place + 1)).font(.system(size: 11, weight: .semibold, design: .monospaced)).foregroundStyle(CardInk.mute)
                    Text(step.title.plain).type(.value, .semibold).foregroundStyle(Tone.strong).lineLimit(1)
                }
            }
        }
    }

    private func sheet(_ table: Block.Table) -> some View {
        let rows = (table.head.map { [$0] } ?? []) + table.rows
        return VStack(alignment: .leading, spacing: 3) {
            ForEach(Array(rows.prefix(4).enumerated()), id: \.offset) { place, row in
                Text(row.map(\.plain).joined(separator: " · ")).type(13.5, place == 0 && table.head != nil ? .semibold : .regular)
                    .foregroundStyle(CardInk.soft).lineLimit(1)
            }
        }
    }
}
