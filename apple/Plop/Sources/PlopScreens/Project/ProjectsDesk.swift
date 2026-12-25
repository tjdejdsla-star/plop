#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// Mac 의 프로젝트 모두: 왼쪽에 목록, 오른쪽에 고른 프로젝트의 스레드가 상태마다 모여 있다.
struct ProjectsDesk: View {
    @Environment(Plop.self) private var plop
    @State private var names: [String] = []
    /// 고른 프로젝트. 빈 이름은 프로젝트가 없는 일.
    @State private var picked: String?
    /// 좁은 창에서 목록으로 돌아와 있나.
    @State private var isListUp = false

    var body: some View {
        GeometryReader { space in
            let width = space.size.width, isNarrow = width < Self.narrow, hasList = !isNarrow || isListUp || picked == nil
            HStack(spacing: 0) {
                if hasList { list.frame(width: isNarrow ? width : min(410, max(340, width * 0.31), max(300, width - 420))).background(Tone.paper) }
                if !isNarrow { Tone.line.frame(width: 1) }
                if !isNarrow || !hasList {
                    ZStack {
                        if let picked { ProjectSheet(name: picked, back: isNarrow ? { isListUp = true } : nil).id(picked) }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .background(Tone.card)
                }
            }
        }
        .onChange(of: plop.projects.cards.value, initial: true) { gather() }
        .onChange(of: plop.threads.board.rooms) { gather() }
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    /// 이보다 좁으면 목록과 고른 프로젝트를 나란히 놓지 않고 한 장씩 보인다.
    private static let narrow: CGFloat = 720

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(say("프로젝트")).tracking(-0.9).type(28, .bold).foregroundStyle(Tone.strong)
                .padding(.top, 54).padding(.horizontal, 24)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(names, id: \.self) { name in ProjectRow(name: name, chosen: name == picked) { choose(name) } }
                    if names.isEmpty, plop.projects.cards.fault ?? plop.threads.bench.fault != nil {
                        MissedLine { await again() }.padding(.horizontal, 24).padding(.top, 10)
                    }
                }
                .dropSelection(radius: 14)
                .padding(.horizontal, 10)
                .padding(.top, 10)
                .padding(.bottom, 40)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func again() async {
        await plop.projects.cards.reload()
        await plop.threads.bench.reload()
    }

    private func choose(_ name: String) {
        withAnimation(Move.small) { picked = name }
        isListUp = false
    }

    /// 요즘 것부터. 프로젝트가 없는 일은 비어 있어도 맨 끝에 있다. plop 이 있을 법하다고만 본 것은 두지 않는다.
    private func gather() {
        // 둘 다 와야 차례를 안다. 먼저 온 것으로 고르면 "그 밖의 일"이 골라진 채 열린다
        guard let cards = plop.projects.cards.value, plop.threads.bench.value != nil else { return }
        let last = plop.threads.board.rooms.mapValues { rows in rows.compactMap(\.updated).max() ?? .distantPast }
        let sorted = cards.filter { !$0.isMaybe }.sorted { last[$0.name] ?? .distantPast > last[$1.name] ?? .distantPast }
        let new = sorted.map(\.name) + [""]
        if names != new { names = new }
        if picked.map({ !new.contains($0) }) ?? true { picked = new.first }
    }
}

/// 목록 한 줄: 이름, 요즘 스레드들의 이름, 오른쪽에 상태 하나.
private struct ProjectRow: View {
    let name: String
    let chosen: Bool
    let open: () -> Void
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.sure) private var sure

    var body: some View {
        RowButton(chosen: chosen, action: open) { face }
            .heldMenu { name.isEmpty ? [] : ProjectActs(name: name, isPinned: card?.isPinned == true, plop: plop, go: go, sure: sure).groups }
            .help(card?.about ?? "")
    }

    private var card: Project? { plop.projects.cards.value?.first { $0.name == name } }

    /// 요즘 손댄 셋.
    private func recent(_ rows: [Bench]) -> ArraySlice<Bench> { rows.sorted { $0.updated ?? .distantPast > $1.updated ?? .distantPast }.prefix(3) }

    private var face: some View {
        let rows = plop.threads.board.rooms[name] ?? []
        let mine = rows.count { $0.phase == .mine }
        return HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(name.isEmpty ? say("그 밖의 일") : name).tracking(-0.17).type(15, .semibold).foregroundStyle(Tone.text)
                if !rows.isEmpty { Text(recent(rows).map(\.title).joined(separator: ", ")).type(13).foregroundStyle(Tone.faint) }
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            if mine > 0 {
                Text(say("내 차례 \(mine)")).type(12, .semibold).foregroundStyle(Tone.text).fixedSize()
            } else if rows.contains(where: { $0.phase == .working }) {
                Circle().fill(Tone.text).frame(width: 6, height: 6).accessibilityLabel(say("하는 중"))
            }
        }
        .padding(.horizontal, 14)
        .frame(height: 56)
    }
}

/// 고른 프로젝트의 한 장.
private struct ProjectSheet: View {
    let name: String
    /// 한 장씩 보이는 좁은 창에서 목록으로.
    let back: (() -> Void)?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var hand = Hand()

    var body: some View {
        let rows = (plop.threads.board.rooms[name] ?? []).sorted { $0.updated ?? .distantPast > $1.updated ?? .distantPast }
        VStack(alignment: .leading, spacing: 0) {
            head
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(Self.parts, id: \.0) { title, phases in part(title, rows.filter { phases.contains($0.phase) }) }
                    if rows.isEmpty {
                        Text(say("이 프로젝트에 아직 스레드가 없어요.")).type(14).foregroundStyle(Tone.faint).padding(.horizontal, 14).padding(.top, 20)
                    }
                }
                .padding(.horizontal, 10)
                .padding(.top, 4)
                .padding(.bottom, 40)
            }
        }
    }

    private static var parts: [(String, [Bench.Phase])] {
        [(say("내 차례"), [.mine]), (say("하는 중"), [.working, .waiting]), (say("새 결과"), [.fresh]), (say("끝남"), [.done]), (say("나중에"), [.later])]
    }

    private var head: some View {
        HStack(spacing: 10) {
            if let back { DeskButton(.back, say("프로젝트 모두 보기"), action: back) }
            VStack(alignment: .leading, spacing: 1) {
                Text(say("프로젝트")).type(12).foregroundStyle(Tone.faint)
                Text(name.isEmpty ? say("그 밖의 일") : name).type(15, .semibold).foregroundStyle(Tone.text).accessibilityAddTraits(.isHeader)
            }
            .lineLimit(1)
            Spacer(minLength: 8)
            if !name.isEmpty { DeskButton(.talk, say("대화하기")) { go(.room(name)) } }
            DeskButton(.plus, say("이 프로젝트에 맡기기")) { go(.newThread(project: name.isEmpty ? nil : name)) }
        }
        .frame(height: 54)
        .padding(.leading, back == nil ? 24 : 12)
        .padding(.trailing, 16)
    }

    @ViewBuilder private func part(_ title: String, _ rows: [Bench]) -> some View {
        if !rows.isEmpty {
            Text(title).type(13, .semibold).foregroundStyle(Tone.faint).accessibilityAddTraits(.isHeader)
                .padding(EdgeInsets(top: 20, leading: 14, bottom: 8, trailing: 14))
            ForEach(rows) { SheetLine(row: $0, hand: hand) }
        }
    }
}

private struct SheetLine: View {
    let row: Bench
    let hand: Hand
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        Button { go(.thread(row.id)) } label: { face }
            .buttonStyle(DeskStyle(radius: 14, ink: Tone.text))
            .threadMenu(row, hand)
    }

    private var face: some View {
        HStack(alignment: .top, spacing: 0) {
            mark.frame(width: 30, height: 21).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                Text(row.title).tracking(-0.17).lineSpacing(2).type(15, .semibold).foregroundStyle(Tone.text)
                if let line { Text(line).lineSpacing(3).type(13).foregroundStyle(Tone.faint) }
            }
            .lineLimit(2)
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(EdgeInsets(top: 10, leading: 4, bottom: 10, trailing: 12))
    }

    /// 내 차례는 물음 그대로, 새 결과는 첫 문장만.
    private var line: String? {
        switch row.phase {
        case .mine: row.need?.text ?? row.line
        case .fresh: row.line?.firstSentence
        case .done: plop.firstTime(of: row.job) ?? row.line
        default: row.line
        }
    }

    /// 내 차례는 큰 점, 하는 중은 작은 점, 새 결과는 고리, 나머지는 옅은 점.
    @ViewBuilder private var mark: some View {
        switch row.phase {
        case .mine: Circle().fill(Tone.text).frame(width: 9, height: 9)
        case .working, .waiting: Circle().fill(Tone.text).frame(width: 7, height: 7)
        case .fresh: Circle().strokeBorder(Tone.text, lineWidth: 1.75).frame(width: 9, height: 9)
        case .done, .later: Circle().fill(Tone.trace).frame(width: 5, height: 5)
        }
    }
}

private extension String {
    /// 첫 문장. 물음표와 느낌표는 남기고 마침표는 뗀다.
    var firstSentence: String {
        var cut = self[...]
        for end in [". ", "\n"] { if let at = cut.range(of: end) { cut = cut[..<at.lowerBound] } }
        for end in ["? ", "! "] { if let at = cut.range(of: end) { cut = cut[...at.lowerBound] } }
        while cut.hasSuffix(".") { cut.removeLast() }
        return String(cut)
    }
}
#endif
