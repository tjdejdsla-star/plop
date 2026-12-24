import PlopDesign
import SwiftUI

extension EnvironmentValues {
    /// 글이 놓일 폭. 표가 어떤 꼴로 들어갈지 미리 알아야 한다. 모르면 표가 스스로 잰다.
    @Entry var room: CGFloat?
    /// 찾기. 지금 보는 찾은 글을 가진 줄이 스스로 그리로 굴린다.
    @Entry var finder: Finder?
}

extension View {
    /// 글이 놓일 폭을 미리 안다면 알려 준다. 말풍선 안의 표가 첫 장부터 제 높이로 놓인다.
    ///
    ///     Snippet(writing, lines: 12).textRoom(268)
    public func textRoom(_ width: CGFloat?) -> some View { environment(\.room, width) }

    /// 지금 보는 찾은 글이 이 안에 있다면, 찾기가 옮겨 올 때 여기까지 굴린다.
    func beacon(_ isHere: Bool) -> some View { background { if isHere { Beacon().allowsHitTesting(false) } } }
}

/// 펼친 머리들.
@Observable final class Folding {
    var open: Set<Int> = []

    func shows(_ under: Int?) -> Bool { under.map(open.contains) ?? true }

    func toggle(_ id: Int) { if open.remove(id) == nil { open.insert(id) } }
}

/// 조각 하나를 갈래에 맞는 뷰로.
struct PartRow: View {
    let part: Part
    let folding: Folding
    let finder: Finder?
    @Environment(\.setting) private var setting
    @Environment(\.room) private var room

    var body: some View {
        let block = part.blocks[0], hits = finder?.hits(in: part.blocks) ?? []
        let indent = (part.isProse ? 0 : CGFloat(block.depth) * setting.pt(ProseText.step)) + CGFloat(block.quote) * QuoteBars.step
        Group {
            if part.isProse {
                ProseBox(part: part, setting: setting, hits: hits, current: finder?.current)
            } else {
                Solid(block: block, folding: folding, hits: hits, current: finder?.current)
            }
        }
        .environment(\.room, room.map { $0 - indent })
        .environment(\.finder, finder)
        .padding(.leading, indent)
        .background(alignment: .leading) { if block.quote > 0 { QuoteBars(count: block.quote) } }
        .padding(.top, setting.points(part.above))
    }
}

/// 인용의 세로줄.
struct QuoteBars: View {
    static let step: CGFloat = 14, width: CGFloat = 1.5
    let count: Int
    @Environment(\.setting) private var setting

    var body: some View {
        HStack(spacing: Self.step - Self.width) {
            ForEach(0..<count, id: \.self) { _ in setting.look.line.frame(width: Self.width) }
        }
        .accessibilityElement()
        .accessibilityLabel(Words.quote)
        .accessibilityAddTraits(.isStaticText)
    }
}

/// 이어지는 글이 아닌 덩이들: 표, 코드, 그림, 강조, 접힌 머리.
struct Solid: View {
    let block: Block
    let folding: Folding
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    @Environment(\.setting) private var setting

    private var isHere: Bool { current.map(hits.contains) ?? false }

    var body: some View {
        switch block.body {
        case .heading(let h): FoldHead(text: h.text, isOpen: folding.open.contains(block.id), hits: hits, current: current) { folding.toggle(block.id) }.beacon(isHere)
        case .callout(let c): CalloutBlock(callout: c, block: block, hits: hits, current: current)
        case .code(let c) where c.open && c.language?.lowercased() == "mermaid": Drawing()
        case .code(let c): CodeBlock(code: c, hits: hits, current: current)
        case .table(let t): TableBlock(table: t, hits: hits, current: current)
        case .picture(let p): PictureBlock(picture: p, hits: hits, current: current).beacon(isHere)
        case .rule: Hairline(color: setting.look.line).padding(.horizontal, setting.em(0.2)).accessibilityHidden(true)
        case .steps(let list): StepsBlock(steps: list, hits: hits, current: current)
        case .chart(let c): ChartBlock(chart: c)
        case .math(let s): MathBlock(text: s, hits: hits, current: current).beacon(isHere)
        case .paragraph, .item: EmptyView()
        }
    }
}

/// 누르면 아래가 펼쳐지는 머리.
struct FoldHead: View {
    let text: Inline
    let isOpen: Bool
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    let toggle: () -> Void
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts

    var body: some View {
        Button(action: toggle) {
            HStack(spacing: 6) {
                Text(setting.attributed(text, face: setting.face(setting.body - 0.5, .semibold), tone: .soft, acts: acts, hits: hits, current: current))
                Image(systemName: "chevron.right")
                    .font(.system(size: setting.small - 1, weight: .semibold))
                    .foregroundStyle(setting.look.faint)
                    .rotationEffect(.degrees(isOpen ? 90 : 0))
                    .animation(.snappy(duration: 0.2), value: isOpen)
            }
            .frame(maxWidth: .infinity, minHeight: 34, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .feel(isOpen)
        .accessibilityAddTraits(.isHeader)
        .accessibilityValue(isOpen ? Words.opened : Words.folded)
    }
}

/// 꼭 읽어야 할 것(핵심, 주의, 팁, 참고).
struct CalloutBlock: View {
    let callout: Block.Callout
    let block: Block
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(callout.label ?? Words.label(callout.kind))
                .font(setting.face(setting.small, .bold).font).tracking(0.6)
                .foregroundStyle(callout.kind == .key || callout.kind == .tip ? setting.look.ink : setting.look.faint)
            if setting.flat {
                Text(setting.attributed(callout.text, face: setting.text, tone: .soft, acts: acts)).line(setting.line, setting.text)
            } else {
                ProseBox(part: Part(blocks: [Block(id: block.id, .paragraph(callout.text))], end: 0, above: .none), setting: setting, hits: hits, current: current)
            }
        }
        .padding(.leading, 15)
        .padding(.vertical, 2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .leading) { bar }
    }

    /// 상자 없이 왼쪽의 가는 줄만 둔다. 꼭 볼 것일수록 짙고 굵다.
    private var bar: some View {
        let tone = callout.kind == .key || callout.kind == .tip ? setting.look.ink : callout.kind == .warn ? setting.look.faint : setting.look.line
        return tone.frame(width: callout.kind == .key || callout.kind == .warn ? 2 : 1.5)
    }
}

/// 그림의 글이 아직 다 오지 않았다. 그림 말로 쓴 글을 그대로 보이지 않는다.
private struct Drawing: View {
    @Environment(\.setting) private var setting

    var body: some View {
        Text(Words.drawing)
            .font(setting.face(setting.table).font)
            .foregroundStyle(setting.look.soft)
            .frame(maxWidth: .infinity, minHeight: setting.line * 4)
            .background(setting.look.fill, in: .rect(cornerRadius: setting.look.radius))
    }
}

/// 풀어 쓴 수식.
struct MathBlock: View {
    let text: String
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    @Environment(\.setting) private var setting

    var body: some View {
        Text(setting.marked(AttributedString(text), hits, current))
            .font(text.hasHangul ? setting.text.font : .system(size: setting.body * 1.06, design: .serif))
            .foregroundStyle(setting.look.ink)
            .line(setting.line, setting.text)
            .textSelection(.enabled)
            .padding(.leading, setting.pt(ProseText.step))
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// 그림. 앱이 보일 크기로 줄여 준 것을 놓는다.
struct PictureBlock: View {
    let picture: Block.Picture
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts
    @Environment(\.room) private var room
    @Environment(\.displayScale) private var scale
    @State private var image: CGImage?
    @State private var lost = false

    private static let tall: CGFloat = 620

    var body: some View {
        VStack(alignment: .leading, spacing: setting.em(0.5)) {
            if let image {
                Button { press() } label: { shown(image) }.buttonStyle(.plain).disabled(acts.enlarge == nil && picture.link == nil)
            } else {
                setting.look.fill
                    .frame(height: lost ? setting.line * 3 : 180)
                    .overlay { if lost { Text(Words.lostPicture).font(setting.face(setting.table).font).foregroundStyle(setting.look.soft) } }
                    .clipShape(.rect(cornerRadius: setting.look.radius))
            }
            if let caption = picture.caption { Text(setting.marked(AttributedString(caption), hits, current)).font(setting.face(setting.small + 1).font).foregroundStyle(setting.look.soft) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(picture.alt)
        .accessibilityAddTraits(.isImage)
        .task(id: picture.source) {
            let width = (room ?? setting.look.width) * scale
            let got = await acts.picture(picture.source, CGSize(width: width, height: Self.tall * 2 * scale))
            guard !Task.isCancelled else { return }
            (image, lost) = (got, got == nil)
        }
    }

    private func shown(_ image: CGImage) -> some View {
        Image(decorative: image, scale: scale)
            .resizable()
            .aspectRatio(contentMode: .fit)
            .frame(maxWidth: CGFloat(image.width) / scale, maxHeight: Self.tall)
            .clipShape(.rect(cornerRadius: setting.look.radius))
            .overlay { RoundedRectangle(cornerRadius: setting.look.radius).strokeBorder(setting.look.line, lineWidth: 0.5) }
    }

    private func press() {
        if let link = picture.link.flatMap(acts.url) { acts.open(link) } else { acts.enlarge?(picture) }
    }
}

nonisolated extension Block.Picture {
    /// 그림 아래에 적을 말. 파일 이름이나 "image" 같은 말은 설명이 아니다.
    var caption: String? {
        let words = alt.trimmed
        guard words.count > 1, !["image", "그림", "사진", "screenshot", "img"].contains(words.lowercased()), !words.contains("."), !words.contains("/") else { return nil }
        return String(words)
    }
}
