import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트마다의 스레드. 한 번에 하나만 펼친다.
struct DrawerProjects: View {
    @Environment(Plop.self) private var plop

    var body: some View {
        let shelf = plop.projects.cards
        DrawerFolders(projects: shelf.value ?? []).task { await shelf.watch() }
    }
}

private struct DrawerFolders: View {
    private struct Folder: Identifiable {
        let project: Project
        let lines: [DrawerLine]
        let turns: Int
        let mark: PlopDesign.Mark
        var id: String { project.name }

        init(_ project: Project) {
            self.project = project
            turns = project.threads.count { $0.mark == .mine }
            let first = project.threads.min { $0.mark.order < $1.mark.order }
            mark = first?.mark == .rest ? (project.threads.contains { $0.later != nil } ? .waiting : .none) : first?.glance ?? .none
            // 고정한 것, 그 안에서 급한 것부터. 같으면 온 차례 그대로
            let sorted = project.threads.enumerated().sorted {
                let a = ($0.element.isPinned ? 0 : 1, $0.element.mark.order, $0.offset)
                return a < ($1.element.isPinned ? 0 : 1, $1.element.mark.order, $1.offset)
            }
            lines = DrawerLine.all(sorted.map(\.element))
        }
    }

    private let folders: [Folder]
    @AppStorage("drawer.project") private var open = ""
    @State private var hand = Hand()
    @Environment(\.reach) private var reach

    init(projects: [Project]) {
        let known = projects.map(Folder.init).filter { !$0.project.isMaybe || $0.mark == .running }
        // 하는 중인 프로젝트를 앞으로
        folders = known.filter { $0.mark == .running } + known.filter { $0.mark != .running }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !folders.isEmpty { DrawerTitle(say("프로젝트별 보기")).padding(.top, Space.large) }
            ForEach(folders) { folder in
                DrawerFolder(
                    project: folder.project, lines: folder.lines, turns: folder.turns, mark: folder.mark, hand: hand, isOpen: open == folder.id
                ) { fold(folder.id) }
                .id(folder.id)
            }
        }
        .lively(open)
        .feel(open)
    }

    private func fold(_ id: String) {
        let opens = open != id
        withAnimation(.spring(response: 0.42, dampingFraction: 0.86)) { open = opens ? id : "" }
        guard opens else { return }
        // 펼친 줄이 화면 아래에 가리면 보일 만큼만 올라온다
        Task {
            try? await Task.sleep(for: .milliseconds(260))
            if open == id { reach?.to(id) }
        }
    }
}

private struct DrawerFolder: View {
    let project: Project
    let lines: [DrawerLine]
    let turns: Int
    let mark: PlopDesign.Mark
    let hand: Hand
    let isOpen: Bool
    let fold: () -> Void
    @State private var renaming = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if renaming {
                RenameField(project.name) { renaming = false } save: { plop.rename(project: project.name, to: $0) }.padding(.vertical, Space.tight)
            } else {
                HStack(spacing: 0) {
                    name
                    chevron
                }
            }
            VStack(alignment: .leading, spacing: 0) { if isOpen { leaves } }
                .frame(maxWidth: .infinity, alignment: .topLeading)
                .clipped()
        }
    }

    private var name: some View {
        Button { go(.room(project.name)) } label: {
            HStack(spacing: 2) {
                Text(project.name).type(16, .medium).foregroundStyle(Tone.muted).lineLimit(1)
                Spacer(minLength: 6)
                if turns > 1 { Text("\(turns)").type(.sub, .medium).foregroundStyle(Tone.faint) }
                mark
            }
            .frame(minHeight: Extent.row)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("프로젝트 방을 열어요"))
        .heldMenu { ProjectActs(name: project.name, isPinned: project.isPinned, plop: plop, go: go, rename: { renaming = true }).held }
        .slides(project.name, inset: 16, end: 10) {
            [
                SlideAct(say("이름 변경"), .rename) { renaming = true },
                SlideAct(say("삭제"), .trash, isDanger: true) { plop.delete(project: project.name) },
            ]
        }
    }

    private var chevron: some View {
        Button(action: fold) {
            Glyph(.next, 14, .semibold).foregroundStyle(Tone.faint)
                .rotationEffect(.degrees(isOpen ? 90 : 0))
                .frame(width: 44, height: Extent.row)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(isOpen ? say("\(project.name) 스레드 접기") : say("\(project.name) 스레드 펼치기"))
    }

    @ViewBuilder private var leaves: some View {
        ForEach(lines.prefix(3)) { DrawerLeaf(line: $0, project: project.name, hand: hand) }
        if lines.isEmpty {
            Text(say("작업 없음")).type(14).foregroundStyle(Tone.faint).padding(.leading, Space.large).frame(minHeight: Extent.row)
        }
        if lines.count > 3 {
            Button { go(.room(project.name)) } label: {
                Text(say("그 밖에 \(lines.count - 3)개")).type(14, .medium).foregroundStyle(Tone.faint)
                    .padding(.leading, Space.large)
                    .frame(maxWidth: .infinity, minHeight: Extent.row, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(say("\(project.name) 스레드 \(lines.count - 3)개 더 보기"))
        }
        Color.clear.frame(height: Space.tight)
    }
}

/// 펼친 프로젝트 아래의 스레드 한 줄. 메뉴와 미는 단추는 작업실의 줄과 같다.
private struct DrawerLeaf: View {
    let line: DrawerLine
    let project: String
    let hand: Hand
    @State private var isOpen = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if hand.deed(on: line.id) == .rename {
            RenameField(line.chat.title, done: hand.drop) { plop.rename(thread: line.id, $0) }.padding(.leading, Space.large)
        } else {
            row
        }
    }

    private var row: some View {
        let bench = Bench(line.chat, in: project), menu = ThreadMenu(row: bench, plop: plop, hand: hand, apart: nil, picks: false)
        return VStack(alignment: .leading, spacing: 0) {
            Button { go(.thread(line.id)) } label: { face }
                .buttonStyle(.plain)
                .heldMenu { menu.groups }
                .popup(hand.isOpen(on: line.id)) { ThreadPanel(row: bench, deed: hand.deed(on: line.id)) }
                .slides(line.chat.title, inset: 16, end: 10) { menu.slides }
            if isOpen { DrawerShows(line: line).padding(.leading, 6).padding(.bottom, 10).transition(.opacity.combined(with: .offset(y: -6))) }
        }
        .padding(.leading, Space.large)
    }

    private var face: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(line.chat.title).type(14, .medium).foregroundStyle(line.chat.mark == .rest ? Tone.faint : Tone.muted).lineLimit(1)
                if let hint = line.hint { Text(hint).type(12).foregroundStyle(Tone.faint).lineLimit(1) }
            }
            .padding(.vertical, line.hint == nil ? 0 : 6)
            if line.chat.isPinned { Glyph(.pin, 10, .medium).foregroundStyle(Tone.faint).padding(.leading, -4).accessibilityLabel(say("고정함")) }
            if !line.shows.isEmpty { DrawerFold(isOpen: $isOpen).padding(.leading, -10) }
            Spacer(minLength: 6)
            DrawerDraft(thread: line.id)
            line.chat.glance
        }
        .padding(.trailing, 14)
        .frame(minHeight: Extent.row)
        .contentShape(Rectangle())
    }
}
