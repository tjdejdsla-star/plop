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

    var body: some View {
        GeometryReader { space in
            HStack(spacing: 0) {
                list.frame(width: min(max(340, space.size.width * 0.31), max(260, space.size.width - 340))).background(Tone.side)
                Tone.line.frame(width: 1)
                ZStack {
                    if let picked { ProjectSheet(name: picked).id(picked) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
        }
        .onChange(of: plop.projects.cards.value, initial: true) { gather() }
        .onChange(of: plop.threads.board.rooms, initial: true) { gather() }
        .task { await plop.projects.cards.watch() }
        .task { await plop.threads.bench.watch() }
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(say("프로젝트")).type(28, .bold).tracking(-0.9).foregroundStyle(Tone.strong)
                .padding(.top, 54).padding(.horizontal, 24)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(names, id: \.self) { name in ProjectRow(name: name, chosen: name == picked) { withAnimation(Move.small) { picked = name } } }
                    if names.isEmpty, plop.projects.cards.value != nil {
                        Text(say("plop 에 맡기면 알아서 프로젝트로 묶여요")).type(14).foregroundStyle(Tone.faint).padding(.horizontal, 14).padding(.top, 18)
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

    /// 고정한 것부터, 그다음은 요즘 것부터. 프로젝트가 없는 일은 맨 끝.
    private func gather() {
        let rooms = plop.threads.board.rooms
        let cards = plop.projects.cards.value ?? []
        let last = rooms.mapValues { rows in rows.compactMap(\.updated).max() ?? .distantPast }
        let sorted = cards.sorted { ($0.isPinned ? 1 : 0, last[$0.name] ?? .distantPast) > ($1.isPinned ? 1 : 0, last[$1.name] ?? .distantPast) }
        let new = sorted.map(\.name) + (plop.threads.board.loose.isEmpty ? [] : [""])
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
    @State private var isRenaming = false

    var body: some View {
        if isRenaming {
            RenameField(name) { isRenaming = false } save: { plop.rename(project: name, to: $0) }.padding(.horizontal, 14).frame(height: 56)
        } else {
            RowButton(chosen: chosen, action: open) { face }
                .heldMenu { name.isEmpty ? [] : ProjectActs(name: name, isPinned: card?.isPinned == true, plop: plop, go: go, rename: { isRenaming = true }).groups }
                .help(card?.about ?? "")
        }
    }

    private var card: Project? { plop.projects.cards.value?.first { $0.name == name } }

    private var face: some View {
        let rows = plop.threads.board.rooms[name] ?? []
        let mine = rows.count { $0.phase == .mine }
        return HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(name.isEmpty ? say("그 밖의 일") : name).type(15, .semibold).tracking(-0.17).foregroundStyle(Tone.text)
                if !rows.isEmpty { Text(rows.prefix(3).map(\.title).joined(separator: ", ")).type(13).foregroundStyle(Tone.faint) }
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            if card?.isPinned == true { Glyph(.pin, 10).foregroundStyle(Tone.trace) }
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
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var hand = Hand()

    var body: some View {
        let rows = plop.threads.board.rooms[name] ?? []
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
        .padding(.leading, 24)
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
    @Environment(\.apart) private var apart

    var body: some View {
        if hand.deed(on: row.id) == .rename {
            RenameField(row.title, done: hand.drop) { plop.rename(thread: row.id, $0) }.padding(.horizontal, 14)
        } else {
            Button { go(.thread(row.id)) } label: { face }
                .buttonStyle(DeskStyle(radius: 14, ink: Tone.text))
                .heldMenu { ThreadMenu(row: row, plop: plop, hand: hand, apart: apart, picks: false).groups }
                .popup(hand.isOpen(on: row.id)) { ThreadPanel(row: row, deed: hand.deed(on: row.id)) }
        }
    }

    private var face: some View {
        HStack(alignment: .top, spacing: 0) {
            mark.frame(width: 30, height: 21).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                Text(row.title).type(15, .semibold).tracking(-0.17).foregroundStyle(Tone.text).lineSpacing(2)
                if let line = row.line { Text(line).type(13).foregroundStyle(Tone.faint).lineSpacing(3) }
            }
            .lineLimit(2)
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(EdgeInsets(top: 10, leading: 4, bottom: 10, trailing: 12))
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
#endif
