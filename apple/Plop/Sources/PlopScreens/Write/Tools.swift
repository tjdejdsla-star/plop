import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업 폴더. 고르지 않으면 plop 이 말을 보고 찾는다.
struct FolderButton: View {
    let pen: Pen
    let thread: Int?
    @Binding var open: Bool

    var body: some View {
        ComposerTool(say("작업 폴더"), lit: open) { open.toggle() } face: {
            Glyph(.folder, pick(15, 12), .medium, filled: pen.folder != nil).foregroundStyle(Tone.faint)
        }
        .accessibilityValue(pen.folder?.name ?? say("자동 찾기"))
        .popup($open) { FolderPage(pen: pen, thread: thread, back: nil) { open = false } }
    }
}

/// 권한. 이번 말에 따로 정했을 때만 이름이 보인다.
struct LevelButton: View {
    let pen: Pen
    let plop: Plop
    let thread: Int?
    @Binding var open: Bool

    var body: some View {
        ComposerTool(say("권한 방식"), lit: open) { open.toggle() } face: {
            HStack(spacing: 5) {
                Glyph(.shield, pick(16, 18)).foregroundStyle(now == .full ? Tone.free : Tone.muted)
                if let level = pen.level { Text(level.name).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(1).fixedSize() }
            }
            .padding(.horizontal, pen.level == nil ? 0 : pick(6, 9))
        }
        .accessibilityValue(now?.name ?? say("기본값"))
        .popup($open) { LevelPage(level: Bindable(pen).level, thread: thread, isRoot: true) { open = false } }
        .task { plop.settings.permission.know() }
    }

    private var now: Level? {
        let set = plop.settings.permission.value
        return pen.level ?? thread.flatMap { set?.threads[$0] } ?? set?.level
    }
}

/// 어디로 보낼 말인지(Mac). 폰에서는 화면이 곧 보낼 곳이라 없다.
struct AimButton: View {
    let pen: Pen
    let plop: Plop
    let chat: OpenChat?
    let most: CGFloat
    @State private var open = false
    @Environment(\.go) private var go

    var body: some View {
        if let words {
            ComposerTool(say("보낼 곳"), lit: open) { open.toggle() } face: {
                HStack(spacing: 5) {
                    Text(words).type(.sub).lineLimit(1).frame(maxWidth: most, alignment: .leading).fixedSize(horizontal: true, vertical: false)
                    Glyph(.down, 9)
                }
                .foregroundStyle(Tone.muted)
                .padding(.horizontal, 7)
            }
            .accessibilityValue(words)
            .popup($open) {
                switch pen.target {
                case .home, .new: ProjectPage(pen: pen, isRoot: true) { open = false }
                default: MenuList(places)
                }
            }
        }
    }

    private var words: String? {
        switch pen.target {
        case .home, .new: pen.project ?? sayOne("프로젝트")
        case .thread: say("이 스레드")
        case .room: say("프로젝트 전체")
        case .job, .memo: nil
        }
    }

    private var project: String? {
        if case .room(let name) = pen.target { name } else { chat?.chat?.project }
    }

    /// 쓰던 말을 들고 그 자리로 간다.
    private var places: [[MenuItem]] {
        let rows = project.flatMap { plop.threads.board.rooms[$0] } ?? []
        var top: [MenuItem] = []
        if let project { top.append(MenuItem(say("프로젝트 전체"), .project, chosen: chat == nil) { move(to: .room(project), .room(project)) }) }
        if let chat { top.append(MenuItem(say("새 스레드로 갈라서"), .move, chosen: pen.branch != nil) { pen.branch = pen.branch == nil ? Branching(after: chat.going) : nil }) }
        return [top, rows.prefix(8).map { row in MenuItem(row.title, chosen: row.id == chat?.id) { move(to: .thread(row.id), .thread(row.id)) } }]
    }

    private func move(to target: Target, _ place: Place) {
        guard target != pen.target else { return }
        if !pen.text.isEmpty {
            plop.pens[target].put(pen.text)
            pen.text = ""
        }
        go(place)
    }
}

/// 보내기 전에 무엇이 어디로 가는지 한눈에(Mac).
struct LookButton: View {
    let pen: Pen
    let plop: Plop
    let place: String
    @State private var open = false

    var body: some View {
        GlassButton(.look, say("보낼 내용 확인"), size: .small, filled: open) { open.toggle() }
            .popup($open) { sheet }
    }

    private var sheet: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text(place).type(.row, .semibold).foregroundStyle(Tone.strong).lineLimit(2)
                Spacer(minLength: Space.medium)
                EngineDot(pen.seat.flatMap { AI(engine: $0.engine, model: $0.model) }?.dot ?? .auto)
            }
            VStack(alignment: .leading, spacing: 6) {
                fact(.folder, pen.folder?.name ?? say("폴더 자동 찾기"))
                fact(.shield, say("권한 · \(pen.level?.name ?? say("기본값"))"))
            }
            if !pen.text.isEmpty { Text(pen.text).type(.row).foregroundStyle(Tone.text).textSelection(.enabled).lineLimit(12) }
            ForEach(pen.files) { file in fact(.clip, file.file.name) }
        }
        .padding(18)
        .frame(width: 320, alignment: .leading)
    }

    private func fact(_ icon: Icon, _ words: String) -> some View {
        HStack(spacing: 7) {
            Glyph(icon, 13).frame(width: 16)
            Text(words).type(.sub).lineLimit(1).truncationMode(.middle)
        }
        .foregroundStyle(Tone.muted)
    }
}
