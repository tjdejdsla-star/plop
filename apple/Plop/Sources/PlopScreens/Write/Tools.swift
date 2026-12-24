import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업 폴더. 고르지 않으면 plop 이 말을 보고 찾는다.
struct FolderButton: View {
    let pen: Pen
    let plop: Plop
    let spot: Nearby.Spot
    let near: Nearby
    /// 폴더를 찾는 판이 떠 있나.
    @Binding var open: Bool
    @State private var browses = false

    var body: some View {
        ComposerMenu(say("작업 폴더"), value: pen.folder?.name ?? pick(say("자동 찾기"), say("자동")), detail: pen.folder?.path) {
            FolderLines(pen: pen, near: near.folders) { open = true } browse: { browses = true }
        } face: {
            Glyph(.folder, pick(15, 12), .medium, filled: pen.folder != nil).foregroundStyle(Tone.faint)
        }
        .modifier(FinderPanel(open: $open) { FolderPage(pen: pen, thread: spot.thread, back: nil) { open = false } })
        #if os(macOS)
        .fileImporter(isPresented: $browses, allowedContentTypes: [.folder]) { result in
            if case .success(let url) = result { take(url.path(percentEncoded: false)) }
        }
        .fileDialogConfirmationLabel(say("선택"))
        #endif
    }

    /// 본체가 일해도 된다고 하는 폴더만 고를 수 있다.
    private func take(_ path: String) {
        let path = path.count > 1 && path.hasSuffix("/") ? String(path.dropLast()) : path
        Task {
            let found = await plop.folders(path, project: spot.project, thread: spot.thread)
            if let mine = found.first(where: { $0.path == path }) { pen.folder = mine } else { plop.remark(say("이 폴더는 고를 수 없어요")) }
        }
    }
}

/// 폴더를 찾는 판. Mac 은 단추에 붙은 창, 아이폰은 단추에서 펴지는 유리 판.
private struct FinderPanel<Panel: View>: ViewModifier {
    @Binding var open: Bool
    @ViewBuilder let panel: () -> Panel

    func body(content: Content) -> some View {
        #if os(macOS)
        content.popover(isPresented: $open, arrowEdge: .bottom) { panel().frame(width: 370, height: 375) }
        #else
        content.popup($open, panel)
        #endif
    }
}

/// 권한. 이번 말에 따로 정했을 때만 이름이 보인다.
struct LevelButton: View {
    let pen: Pen
    let plop: Plop
    let thread: Int?
    let project: String?
    /// 이름까지 놓을 자리가 있나.
    let isRoomy: Bool

    var body: some View {
        ComposerMenu(say("권한 방식"), value: words) {
            LevelLines(pen: pen, plop: plop, base: base)
        } face: {
            HStack(spacing: 5) {
                Glyph(.shield, pick(16, 18)).foregroundStyle((pen.level ?? base) == .full ? Tone.free : Tone.muted)
                if let level = pen.level, isRoomy { Text(level.title).type(.sub, .medium).foregroundStyle(Tone.text).lineLimit(1).fixedSize() }
            }
            .padding(.horizontal, pick(6, pen.level != nil && isRoomy ? 9 : 0))
        }
    }

    private var base: Level { plop.settings.permission.value?.level(thread: thread, project: project, engine: pen.seat?.engine) ?? .basic }

    private var words: String { "\((pen.level ?? base).title) · \(pen.level == nil ? say("기본값") : say("이번 요청만"))" }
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
