import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// plop 이 찾아 온 것. 하는 일에 맞춰 날마다 몇 가지를 골라 온다.
public struct TipsView: View {
    @Environment(\.go) private var go

    public init() {}

    public var body: some View {
        Leaf(say("찾아 온 것")) { TipList() } tail: { BarButton(.memo, say("메모")) { go(.memos) } }
    }
}

/// 메모 화면의 한 칸이기도 하다.
struct TipList: View {
    @Environment(Plop.self) private var plop
    @State private var showsHidden = false

    var body: some View {
        Loaded(plop.memos.tips) { page in
            Column(gap: Space.medium) {
                if page.fresh.isEmpty, page.kept.isEmpty { none(page) } else { head(page) }
                ForEach(page.fresh) { TipCard(tip: $0) }
                if !page.kept.isEmpty {
                    SectionHead(say("담은 것"), count: page.kept.count).padding(.top, Space.small)
                    ForEach(page.kept) { TipCard(tip: $0, isKept: true) }
                }
                if !page.hidden.isEmpty { hidden(page.hidden) }
            }
            .refreshable { await plop.memos.tips.reload() }
        } wait: {
            LinesWait()
        }
    }

    private func head(_ page: TipPage) -> some View {
        HStack(spacing: Space.medium) {
            Hint(say("하는 일에 맞을 만한 것을 날마다 골라 와요"))
            find(page)
        }
    }

    @ViewBuilder private func find(_ page: TipPage) -> some View {
        if page.isBusy { ThinkingDots() } else { GlassButton(say("지금 찾기"), .search, size: .small) { plop.findTips() } }
    }

    private func none(_ page: TipPage) -> some View {
        Blank(say("아직 찾아 온 것이 없어요"), .spark, sub: say("하는 일에 맞을 만한 글과 도구를 날마다 골라 와요. 지금 찾아볼 수도 있어요")) {
            if page.isBusy { ThinkingDots() } else { GlassButton(say("지금 찾기"), .search, .main) { plop.findTips() } }
        }
    }

    private func hidden(_ tips: [Tip]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { withAnimation(Move.small) { showsHidden.toggle() } } label: {
                HStack {
                    Text(say("관심 없는 것으로 넘긴 것 \(tips.count)개")).type(.sub).foregroundStyle(Tone.faint)
                    Glyph(.down, 10, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(showsHidden ? 180 : 0))
                    Spacer(minLength: 0)
                }
                .frame(minHeight: Extent.row)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .accessibilityValue(showsHidden ? say("펼침") : say("접힘"))
            if showsHidden {
                Rows {
                    ForEach(tips) { tip in
                        Row(tip.title, sub: tip.why, action: nil) { EmptyView() } tail: { GlassButton(say("되돌리기"), size: .small) { plop.unhide(tip: tip) } }
                    }
                }
            }
        }
    }
}

/// 찾아 온 것 하나. 누르면 원본, 까닭과 해 본다면 할 것까지 적혀 있다.
private struct TipCard: View {
    let tip: Tip
    var isKept = false
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @Environment(\.go) private var go

    var body: some View {
        Card(pad: Space.large) {
            VStack(alignment: .leading, spacing: Space.medium) {
                Button(action: read) {
                    VStack(alignment: .leading, spacing: Space.tight) {
                        Text(from).type(.sub).foregroundStyle(Tone.faint)
                        Text(tip.title).type(.row, .semibold).foregroundStyle(Tone.strong)
                        if let why = tip.why { Text(why).type(.sub).foregroundStyle(Tone.muted) }
                    }
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(DimStyle())
                .accessibilityHint(say("원본을 열어요"))
                if let step = tip.step { Hint(say("해 본다면: \(step)"), .spark) }
                ActRow(items: acts, size: .small)
            }
        }
    }

    private var from: String { [tip.kind, tip.source].compactMap(\.self).joined(separator: " · ") }

    private func read() {
        plop.press(tip: tip.id, .open)
        if let url = tip.url { open(url) }
    }

    private var acts: [ActRow.Item] {
        var out: [ActRow.Item] = [.init(id: "hide", label: say("관심 없음"), role: .side) { plop.hide(tip: tip) }]
        if !isKept { out.append(.init(id: "keep", label: say("담기"), role: tip.step == nil ? .main : .near) { plop.keep(tip: tip) }) }
        if let job = tip.applied?.jobs.first {
            out.append(.init(id: "job", label: say("하는 것 보기"), role: .main) { go(.job(job)) })
        } else if tip.step != nil {
            out.append(.init(id: "do", label: say("해 보기"), role: .main) { plop.apply(tip: tip.id) })
        }
        return out
    }
}
