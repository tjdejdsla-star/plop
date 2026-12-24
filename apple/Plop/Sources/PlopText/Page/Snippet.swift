import SwiftUI

/// 말풍선과 카드 안의 글. 모두 가벼운 `Text` 로 그려 물방울의 일렁임을 그대로 따라간다.
///
///     Snippet(writing)                          // 다 보인다
///     Snippet(writing, lines: 8)                // 여덟 줄까지. 누르면 그 자리에서 펼친다
///     Snippet(writing, lines: 8) { open(job) }  // 누르면 앱이 온 글을 연다
public struct Snippet: View {
    private let writing: Writing
    private let lines: Int?
    private let more: (() -> Void)?
    @State private var folding = Folding()
    @State private var whole = false

    public init(_ writing: Writing, lines: Int? = nil, more: (() -> Void)? = nil) {
        self.writing = writing
        self.lines = lines
        self.more = more
    }

    public var body: some View {
        let limit = whole ? nil : lines
        Shown(brief: writing.brief(limit, open: folding.open), limit: limit, folding: folding) {
            if let more { more() } else { whole = true }
        }
        .typeset(flat: true)
    }

    private struct Shown: View {
        let brief: Writing.Brief
        let limit: Int?
        let folding: Folding
        let more: () -> Void
        @Environment(\.setting) private var setting
        @State private var isCut = false

        var body: some View {
            Cut(limit: limit.map { CGFloat($0) * setting.line }, hides: brief.hides) {
                ForEach(brief.rows) { row in
                    FlatBlock(block: row.block, folding: folding)
                        .layoutValue(key: Cut.Above.self, value: setting.points(row.above))
                        .layoutValue(key: Cut.Line.self, value: setting.line(of: row.block))
                }
                if limit != nil {
                    More(Words.more, action: more)
                        .onGeometryChange(for: Bool.self) { $0.frame(in: .named("snippet")).minY < Cut.away / 2 } action: { isCut = $0 }
                        .accessibilityHidden(!isCut)
                        .layoutValue(key: Cut.IsMore.self, value: true)
                }
            }
            .coordinateSpace(.named("snippet"))
            .clipped()
        }
    }
}

nonisolated extension Writing {
    struct Brief {
        struct Row: Identifiable {
            let block: Block
            let above: Gap
            var id: Int { block.id }
        }
        var rows: [Row] = []
        /// 보이지 않는 덩이가 더 있다
        var hides = false
    }

    /// 말풍선에 보일 덩이들. 덩이마다 한 줄은 차지하므로 줄 수보다 많이 만들 까닭이 없다.
    func brief(_ limit: Int?, open: Set<Int>) -> Brief {
        var out = Brief()
        for block in blocks where block.under.map(open.contains) ?? true {
            if case .rule = block.body { continue }
            if let limit, out.rows.count > limit { out.hides = true; break }
            out.rows.append(.init(block: block, above: out.rows.last.map { Gap(from: $0.block, to: block) } ?? .none))
        }
        return out
    }
}

private extension Setting {
    /// 글줄의 높이. 글줄 사이에서 자를 수 없는 덩이는 0.
    func line(of block: Block) -> CGFloat {
        if case .heading(let h) = block.body, !h.folds { return headingLine(h.level) }
        if case .item = block.body { return item }
        return block.isProse ? line : 0
    }
}

/// 덩이 하나를 `Text` 로.
private struct FlatBlock: View {
    let block: Block
    let folding: Folding
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts

    var body: some View {
        let indent = CGFloat(block.quote) * QuoteBars.step
        Group {
            switch block.body {
            case .heading(let h) where !h.folds:
                let face = setting.heading(h.level)
                Text(setting.attributed(h.text, face: face, tone: .ink, acts: acts)).line(setting.headingLine(h.level), face)
            case .paragraph(let t): words(t).padding(.leading, CGFloat(block.depth) * setting.pt(ProseText.step))
            case .item(let mark, let t):
                HStack(alignment: .top, spacing: setting.pt(ProseText.space)) {
                    sign(mark)
                    words(t, tone: mark == .check(true) ? .soft : .text, line: setting.item)
                }
                .padding(.leading, CGFloat(block.depth - 1) * setting.pt(ProseText.step))
                .accessibilityElement(children: .combine)
            default: Solid(block: block, folding: folding, hits: [], current: nil)
            }
        }
        .frame(maxWidth: isWide ? .infinity : nil, alignment: .leading)
        .padding(.leading, indent)
        .overlay(alignment: .leading) { if block.quote > 0 { QuoteBars(count: block.quote) } }
    }

    /// 표와 코드는 말풍선 폭을 다 쓰고, 짧은 글은 말풍선이 글에 맞게 줄어들게 둔다.
    private var isWide: Bool {
        switch block.body {
        case .code, .table, .chart, .callout, .picture: true
        default: false
        }
    }

    private func words(_ t: Inline, tone: Tone = .text, line: CGFloat? = nil) -> some View {
        Text(setting.attributed(t, face: setting.text, tone: block.quote > 0 ? .faint : tone, acts: acts))
            .line(line ?? setting.line, setting.text)
    }

    @ViewBuilder private func sign(_ mark: Block.Mark) -> some View {
        switch mark {
        case .dot:
            let ring = ProseText.ring(block.depth), size = setting.pt(ring.size)
            Circle().strokeBorder(setting.look.faint, lineWidth: setting.pt(ring.line)).frame(width: size, height: size)
                .padding(.top, (setting.item / 2 + setting.body * 0.36).rounded() - setting.pt(ring.lift) - size)
        case .number(let n):
            Text(verbatim: "\(n).").font(setting.count.font).foregroundStyle(setting.look.faint).lineLimit(1).fixedSize()
                .line(setting.item, setting.count).frame(minWidth: setting.pt(ProseText.number), alignment: .leading)
        case .check(let done):
            Image(systemName: done ? "checkmark.square.fill" : "square")
                .font(.system(size: setting.body * 0.94))
                .foregroundStyle(done ? setting.look.soft : setting.look.faint)
                .frame(minWidth: setting.pt(ProseText.number), minHeight: setting.item, maxHeight: setting.item, alignment: .leading)
                .accessibilityLabel(done ? Words.done : Words.undone)
        }
    }
}

/// 덩이를 세로로 쌓되 정한 높이를 넘으면 글줄 하나를 자르지 않는 자리에서 끊는다. 끊었을 때만 "더 보기"가 자리를 갖는다.
struct Cut: Layout {
    nonisolated struct Above: LayoutValueKey { static let defaultValue: CGFloat = 0 }
    /// 글줄의 높이. 0 이면 가운데를 자를 수 없는 덩이(표, 그림)
    nonisolated struct Line: LayoutValueKey { static let defaultValue: CGFloat = 0 }
    nonisolated struct IsMore: LayoutValueKey { static let defaultValue = false }

    let limit: CGFloat?
    /// 여기 오지 못한 덩이가 더 있다
    let hides: Bool
    nonisolated static let away: CGFloat = 100_000

    nonisolated struct Slot {
        var y: CGFloat
        var size: CGSize
        var shown: Bool
    }

    nonisolated func slots(_ views: Subviews, width: CGFloat?) -> (slots: [Slot], size: CGSize) {
        var out: [Slot] = [], y: CGFloat = 0, widest: CGFloat = 0, isCut = false
        let content = views.filter { !$0[IsMore.self] }, more = views.first { $0[IsMore.self] }
        for (i, view) in content.enumerated() {
            guard !isCut else { out.append(Slot(y: Self.away, size: .zero, shown: false)); continue }
            let above = view[Above.self]
            var size = view.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if let limit, y + above + size.height > limit + 1, !(i == content.count - 1 && !hides && y + above + size.height <= limit + view[Line.self]) {
                isCut = true
                let line = view[Line.self], left = line > 0 ? ((limit - y - above) / line).rounded(.down) * line : 0
                // 첫 덩이는 잘리더라도 무엇인지 보여야 한다
                guard left >= line, left > 0 || i == 0 else { out.append(Slot(y: Self.away, size: .zero, shown: false)); continue }
                if left > 0 { size = view.sizeThatFits(ProposedViewSize(width: width, height: left)) }
            }
            out.append(Slot(y: y + above, size: size, shown: true))
            y += above + size.height
            widest = max(widest, size.width)
        }
        if let more {
            let size = more.sizeThatFits(.unspecified)
            if isCut || (hides && limit != nil) {
                out.append(Slot(y: y + 6, size: size, shown: true))
                y += 6 + size.height
                widest = max(widest, size.width)
            } else {
                out.append(Slot(y: Self.away, size: size, shown: false))
            }
        }
        return (out, CGSize(width: widest, height: y))
    }

    nonisolated func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        slots(subviews, width: proposal.width).size
    }

    nonisolated func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let order = subviews.filter { !$0[IsMore.self] } + subviews.filter { $0[IsMore.self] }
        for (view, slot) in zip(order, slots(subviews, width: bounds.width).slots) {
            view.place(at: CGPoint(x: bounds.minX, y: bounds.minY + slot.y), proposal: ProposedViewSize(slot.shown ? CGSize(width: bounds.width, height: slot.size.height) : slot.size))
        }
    }
}
