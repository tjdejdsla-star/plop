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
                    project: folder.project, lines: folder.lines, turns: folder.turns, mark: folder.mark, isOpen: open == folder.id
                ) {
                    withAnimation(.spring(response: 0.42, dampingFraction: 0.86)) { open = open == folder.id ? "" : folder.id }
                }
            }
        }
        .lively(open)
    }
}

private struct DrawerFolder: View {
    let project: Project
    let lines: [DrawerLine]
    let turns: Int
    let mark: PlopDesign.Mark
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
                Text(project.name).type(.value, .medium).foregroundStyle(Tone.muted).lineLimit(1)
                Spacer(minLength: 6)
                if turns > 1 { Text("\(turns)").type(.sub, .medium).foregroundStyle(Tone.faint) }
                mark
            }
            .frame(minHeight: Extent.row)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("프로젝트 방을 열어요"))
        .heldMenu { ProjectActs(name: project.name, isPinned: project.isPinned, plop: plop, go: go, rename: { renaming = true }).groups }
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
        ForEach(lines.prefix(3)) { DrawerLeaf(line: $0) }
        if lines.isEmpty {
            Text(say("작업 없음")).type(.value).foregroundStyle(Tone.faint).padding(.leading, Space.large).frame(minHeight: Extent.row)
        }
        if lines.count > 3 {
            Button { go(.room(project.name)) } label: {
                Text(say("그 밖에 \(lines.count - 3)개")).type(.sub, .medium).foregroundStyle(Tone.faint)
                    .padding(.leading, Space.large)
                    .frame(maxWidth: .infinity, minHeight: Extent.row, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
        Color.clear.frame(height: Space.tight)
    }
}

/// 펼친 프로젝트 아래의 스레드 한 줄.
private struct DrawerLeaf: View {
    let line: DrawerLine
    @State private var isOpen = false
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { go(.thread(line.id)) } label: { face }.buttonStyle(.plain)
            if isOpen { DrawerShows(line: line).padding(.leading, 6).padding(.bottom, 10).transition(.opacity.combined(with: .offset(y: -6))) }
        }
        .padding(.leading, Space.large)
    }

    private var face: some View {
        HStack(spacing: Space.small) {
            Text(line.chat.title).type(.pill, .medium).foregroundStyle(line.chat.mark == .rest ? Tone.faint : Tone.muted).lineLimit(1)
            if line.chat.isPinned { Glyph(.pin, 10, .medium).foregroundStyle(Tone.faint).accessibilityLabel(say("고정함")) }
            if !line.shows.isEmpty { DrawerFold(isOpen: $isOpen).padding(.leading, -Space.small) }
            Spacer(minLength: 0)
            DrawerDraft(thread: line.id)
            line.chat.glance
        }
        .padding(.trailing, 14)
        .frame(minHeight: Extent.row)
        .contentShape(Rectangle())
    }
}
