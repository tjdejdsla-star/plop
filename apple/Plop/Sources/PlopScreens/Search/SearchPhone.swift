#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 아이폰의 찾는 칸. 상자 없이 밑줄 하나에 큰 글로 쓴다.
struct SearchField: View {
    @Binding var text: String
    /// 글자판의 찾기를 눌렀을 때.
    let keep: () -> Void
    @FocusState private var typing: Bool

    var body: some View {
        HStack(spacing: Space.medium) {
            Glyph(.search, 19).foregroundStyle(Tone.faint)
            TextField("", text: $text, prompt: Text(say("찾기")).foregroundStyle(Tone.trace))
                .type(.title)
                .foregroundStyle(Tone.strong)
                .focused($typing)
                .submitLabel(.search)
                .autocorrectionDisabled()
                .onSubmit(keep)
                .frame(height: Extent.touch)
                .accessibilityLabel(say("일, 대화, 만든 것, 프로젝트 찾기"))
            if !text.isEmpty {
                Button { text = "" } label: {
                    Image(systemName: "xmark.circle.fill").font(.system(size: 18)).foregroundStyle(Tone.trace)
                        .frame(width: 36, height: Extent.touch).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(say("지우기"))
                .transition(.opacity)
            }
        }
        .padding(.bottom, Space.small)
        .overlay(alignment: .bottom) { Rectangle().fill(Tone.strong).frame(height: 1.5) }
        .padding(.horizontal, Space.side)
        .padding(.top, Space.tight)
        .frame(maxWidth: Extent.home)
        .animation(Move.small, value: text.isEmpty)
        .task {
            // 화면이 밀려 들어오는 동안 글자판이 올라오면 움직임이 끊긴다
            try? await Task.sleep(for: .milliseconds(440))
            if text.isEmpty { typing = true }
        }
    }
}

/// 묶음의 이름과 수, 오른쪽의 작은 글 단추.
private struct Cap<Tail: View>: View {
    let title: String
    var count: Int?
    var top: CGFloat = 28
    @ViewBuilder var tail: Tail

    var body: some View {
        HStack(spacing: Space.small) {
            Text(title).tracking(0.25).type(.tag, .semibold).accessibilityAddTraits(.isHeader)
            if let count { Text("\(count)").type(.tag, .medium) }
            Spacer(minLength: 0)
            tail.type(.tag, .medium).buttonStyle(.plain)
        }
        .foregroundStyle(Tone.faint)
        .frame(minHeight: 18)
        .padding(.horizontal, Space.medium)
        .padding(.top, top)
        .padding(.bottom, 10)
    }
}

/// 아직 아무것도 치지 않았을 때: 최근 찾은 말, 최근 일.
struct SearchIdle: View {
    let recent: [String]
    let rows: [Bench]
    let type: (String) -> Void
    let forget: () -> Void
    @Environment(\.go) private var go

    var body: some View {
        if !recent.isEmpty {
            Cap(title: say("최근 찾은 말"), top: 22) { Button(say("지우기"), action: forget) }
            FlowRow(gap: 8, line: 8) {
                ForEach(recent, id: \.self) { word in
                    Button { type(word) } label: {
                        Text(word).type(.value).foregroundStyle(Tone.strong).lineLimit(1)
                            .padding(.horizontal, 15).frame(height: 38).glass(Capsule(), interactive: true)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, Space.medium)
        }
        if rows.isEmpty {
            if recent.isEmpty { Blank(say("일, 대화, 만든 것, 프로젝트를 찾아요"), .search, sub: say("제목이나 내용 한 낱말이면 돼요")).padding(.top, 40) }
        } else {
            Cap(title: say("최근 일"), top: recent.isEmpty ? 22 : 28) {}
            ForEach(rows) { row in
                Button { go(.thread(row.id)) } label: { line(row) }.buttonStyle(PressStyle())
            }
        }
    }
}

private extension SearchIdle {
    /// 하는 중인 일은 누가 하는지를 점으로, 끝난 일은 언제 끝났는지를 말로.
    func line(_ row: Bench) -> some View {
        let isOver = row.phase == .done || row.phase == .fresh, model = row.worker?.codex
        return SearchLine(
            title: row.title, model: isOver ? model.map(Matches.codex) : model,
            sub: isOver ? [row.project, row.updated.map { Moment.date($0) }].compactMap(\.self).joined(separator: " · ") : row.project,
            dot: isOver ? nil : row.worker?.ai.dot, isFirst: row.id == rows.first?.id
        ) { face(row.phase) }
    }

    /// 끝난 일은 줄 끝이 아니라 앞에 놓이므로 자리를 비우지 않고 끝났다는 그림을 둔다.
    @ViewBuilder func face(_ phase: Bench.Phase) -> some View {
        if phase == .done || phase == .fresh { Glyph(.done, 17).foregroundStyle(Tone.muted) } else { phase.treeMark }
    }
}

/// 묶음 하나. 처음에는 몇 줄만 보이고 "더 보기"로 편다.
struct SearchGroup: View {
    let group: MatchGroup
    let isFirst: Bool
    let isOpen: Bool
    let bringing: String?
    let flip: () -> Void
    let press: (Match) -> Void

    var body: some View {
        Cap(title: group.title, count: group.hits.count, top: isFirst ? 22 : 28) {
            if group.isLong { Button(isOpen ? say("접기") : say("더 보기"), action: flip) }
        }
        let shown = isOpen || !group.isLong ? group.hits[...] : group.hits.prefix(MatchGroup.short)
        ForEach(shown) { hit in
            Button { press(hit) } label: {
                SearchLine(title: hit.title, model: hit.model, sub: hit.sub, isFirst: hit.id == shown.first?.id, isBusy: bringing == hit.id) { MatchFace(hit: hit) }
            }
            .buttonStyle(PressStyle())
            .modifier(MatchHold(hit: hit))
        }
    }
}

/// 스레드와 프로젝트의 줄은 제 목록에서처럼 길게 누르고 민다.
private struct MatchHold: ViewModifier {
    let hit: Match
    @State private var hand = Hand()
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.sure) private var sure

    func body(content: Content) -> some View {
        if case .go(.thread(let id, nil)) = hit.deed, let row = plop.threads.board.known[id] {
            content.background(Tone.page).threadMenu(row, hand)
                .slides(row.title) { ThreadMenu(row: row, plop: plop, hand: hand, apart: nil).slides }
        } else if case .go(.room(let name, nil)) = hit.deed {
            let isPinned = plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false
            let acts = ProjectActs(name: name, isPinned: isPinned, plop: plop, go: go, sure: sure)
            content.background(Tone.page).heldMenu { acts.short }.slides(name) { acts.slides }
        } else {
            content
        }
    }
}

/// 찾은 것 한 줄. 두 줄까지의 제목, 작은 글, 꺾쇠. 선은 글에서 시작해 화면 끝까지 간다.
struct SearchLine<Lead: View>: View {
    let title: String
    var model: String?
    let sub: String?
    var dot: PlopDesign.Engine?
    let isFirst: Bool
    var isBusy = false
    @ViewBuilder let lead: Lead

    var body: some View {
        HStack(spacing: 14) {
            lead.frame(width: PlopDesign.Mark.slot)
            VStack(alignment: .leading, spacing: 4) {
                Text(title).type(.row).foregroundStyle(Tone.strong).lineLimit(2)
                if let model { Text(model).type(.sub).foregroundStyle(Tone.faint) }
                if dot != nil || sub != nil {
                    HStack(spacing: 7) {
                        if let dot { EngineDot(dot, side: 6) }
                        if let sub { Text(sub).type(.sub).foregroundStyle(dot == nil ? Tone.muted : Tone.faint).lineLimit(1) }
                    }
                }
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            if isBusy { ProgressView().controlSize(.small) } else { Glyph(.next, 13, .semibold).foregroundStyle(Tone.trace) }
        }
        .padding(.vertical, Space.small)
        .frame(minHeight: sub == nil ? Extent.row : Extent.rowTall)
        .padding(.horizontal, Space.side)
        .overlay(alignment: .top) { if !isFirst { Hairline(from: Space.side + PlopDesign.Mark.slot + 14) } }
        .contentShape(Rectangle())
        .padding(.horizontal, -Space.small)
    }
}

/// 줄 앞의 그림.
private struct MatchFace: View {
    let hit: Match

    var body: some View {
        switch hit.look {
        case .mark(let mark): mark
        case .icon(let icon): Glyph(icon, 18).foregroundStyle(Tone.muted)
        case .project(let name): ProjectMark(name, 18).foregroundStyle(Tone.muted)
        case .engine(let ai): EngineDot(ai.dot, side: 8)
        case .photo(let media, _):
            Photo(media.path, width: PlopDesign.Mark.slot, height: PlopDesign.Mark.slot, words: hit.title).clipShape(RoundedRectangle(cornerRadius: 4))
        }
    }
}

extension Matches {
    /// 아이폰이 놓는 차례와 이름. 이름이 파일이나 때로 이어지는 것은 작은 글에 때를 적는다.
    static func phone(_ groups: [MatchGroup]) -> [MatchGroup] {
        let order: [(id: String, title: String)] = [
            ("threads", say("스레드")), ("projects", say("프로젝트")), ("results", say("끝난 일")), ("talks", say("대화")), ("memos", say("메모")),
            ("files", say("만든 것")), ("auto", say("자동화")),
        ] + (Novel.outside.isIn ? [("commands", say("바로 가기")), ("outside", say("다른 앱에서 하던 대화"))] : [])
        return order.compactMap { slot in groups.first { $0.id == slot.id }.flatMap { MatchGroup(slot.id, slot.title, $0.hits) } }
    }

    /// 지금 도는 일 먼저, 모자라면 최근 것으로.
    static func latest(_ rows: [Bench]) -> [Bench] {
        let newest = rows.sorted { ($0.updated ?? .distantPast) > ($1.updated ?? .distantPast) }
        let live: Set<Bench.Phase> = [.working, .mine, .waiting]
        return Array((newest.filter { live.contains($0.phase) } + newest.filter { !live.contains($0.phase) }).prefix(4))
    }
}
#endif
