import PhotosUI
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 칸 왼쪽의 `+`. 첫 장은 붙이는 것 몇 가지뿐이고, 늘 쓰지 않는 것은 모두 "더 보기" 안에 있다.
struct AddButton: View {
    let pen: Pen
    let plop: Plop
    let chat: OpenChat?
    /// 하던 일에 바로 끼워 넣을지. 도는 일이 없으면 nil.
    let isNow: Binding<Bool>?
    let stop: (() -> Void)?
    let listen: () -> Void
    let record: () -> Void
    @State private var open = false
    @State private var picker: Picker?
    @State private var photos: [PhotosPickerItem] = []

    enum Picker { case photos, shots, files, camera }

    var body: some View {
        GlassButton(.plus, say("더하기"), filled: open) { open.toggle() }
            .popup($open, over: !isMac) { AddMenu(button: self, open: $open) { picker = $0 } }
            .photosPicker(
                isPresented: showing(.photos, .shots), selection: $photos, maxSelectionCount: max(1, Attach.most - pen.files.count),
                matching: picker == .shots ? .screenshots : .any(of: [.images, .videos]))
            .fileImporter(isPresented: showing(.files), allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
                if case .success(let urls) = result { Clip(pen: pen, plop: plop).take(urls) }
            }
            .camera(isPresented: showing(.camera)) { Clip(pen: pen, plop: plop).take($0, type: .jpeg, name: say("사진") + ".jpg") }
            .onChange(of: photos) {
                guard !photos.isEmpty else { return }
                Clip(pen: pen, plop: plop).take(photos)
                photos = []
            }
    }

    private func showing(_ kinds: Picker...) -> Binding<Bool> {
        Binding { picker.map(kinds.contains) ?? false } set: { if !$0, picker.map(kinds.contains) ?? false { picker = nil } }
    }
}

private struct AddMenu: View {
    enum Page { case main, more, seat, project, folder, start, goal, mac, issues }

    let button: AddButton
    @Binding var open: Bool
    let pick: (AddButton.Picker) -> Void
    @State private var page = Page.main
    private var pen: Pen { button.pen }
    private var plop: Plop { button.plop }
    private var chat: OpenChat? { button.chat }

    var body: some View {
        switch page {
        case .main: main
        case .more: more
        case .seat:
            SeatMenu(seat: Bindable(pen).seat, level: Bindable(pen).level, thread: chat?.id, rivals: Bindable(pen).rivals, back: goBack, open: $open)
        case .project: ProjectPage(pen: pen, back: goBack)
        case .folder: FolderPage(pen: pen, thread: chat?.id, back: isMac ? goBack : { page = .main }, done: close)
        case .start: StartPage(pen: pen, back: goBack)
        case .issues: IssuePicker(pen: pen, back: goBack, done: close)
        case .goal: if let chat { GoalPage(thread: chat.id, back: goBack, done: close) }
        case .mac: WorkMacPage(pen: pen, back: goBack, done: close)
        }
    }

    #if os(macOS)
    private var main: some View {
        Panel {
            PanelRow(say("사진 및 동영상…"), .photo) { run { pick(.photos) } }
            PanelRow(say("파일 선택…"), .clip) { run { pick(.files) } }
            if Novel.menus.isIn { PanelRow(say("더 보기"), .dots, opens: true) { page = .more } }
        }
    }
    #else
    private var main: some View {
        VStack(spacing: 0) {
            PlusLine(say("카메라"), .camera) { run { pick(.camera) } }
            PlusLine(say("사진"), .photo) { run { pick(.photos) } }
            PlusLine(say("파일"), .clip) { run { pick(.files) } }
            if pen.target == .home { PlusLine(say("녹음"), .mic) { run(button.record) } }
            PlusLine(say("Mac 폴더 찾기"), .folder) { page = .folder }
            if Novel.menus.isIn { PlusLine(say("더 보기"), .dots) { page = .more } }
        }
        .padding(10)
        .frame(width: 286)
    }
    #endif

    private var more: some View {
        Panel(say("더 보기")) { page = .main } content: {
            if let stop = button.stop { PanelRow(say("멈추기"), .stop) { run(stop) } }
            if let isNow = button.isNow {
                PanelRow(say("하던 일에 바로 반영"), .move, chosen: isNow.wrappedValue) { run { isNow.wrappedValue.toggle() } }
            }
            PanelRow(say("최근 스크린숏"), .mac) {
                #if os(macOS)
                run { Clip(pen: pen, plop: plop).takeLastShot() }
                #else
                run { pick(.shots) }
                #endif
            }
            PanelRow(say("붙여 넣기"), .copy) { run { Clip(pen: pen, plop: plop).takePasteboard() } }
            if isMac { PanelRow(say("말로 쓰기"), .mic) { run(button.listen) } }
            PanelRow(say("가리키기"), .link, note: "@") { run { type("@") } }
            PanelRow(say("자주 쓰는 말"), .talk, note: "/") { run { pen.text = "/"; pen.isTyping = true } }
            PanelLine()
            PanelRow(say("묻기만"), .talk, chosen: pen.mode == .ask) { run { pen.mode = pen.mode == .ask ? .auto : .ask } }
            PanelRow(say("일로 맡기기"), .work, chosen: pen.mode == .task) { run { pen.mode = pen.mode == .task ? .auto : .task } }
            PanelRow(say("맡길 AI"), .spark, opens: true) { page = .seat }
            if picksProject { PanelRow(sayOne("프로젝트"), .project, note: pen.project, opens: true) { page = .project } }
            if isMac { PanelRow(say("작업 폴더"), .folder, note: pen.folder?.name, opens: true) { page = .folder } }
            if picksMac { PanelRow(say("어느 컴퓨터에서"), .mac, note: pen.macName, opens: true) { page = .mac } }
            if plop.settings.depth == .pro {
                PanelLine()
                PanelRow(say("이슈와 PR"), .link, opens: true) { page = .issues }
                PanelRow(say("시작하는 곳"), .move, note: pen.start?.name, opens: true) { page = .start }
                if chat != nil { PanelRow(say("끝의 기준"), .check, opens: true) { page = .goal } }
            }
        }
    }

    private var picksProject: Bool {
        switch pen.target {
        case .home, .new: true
        default: false
        }
    }

    /// 스레드나 결과에 딸린 말은 그것이 있는 컴퓨터에서만 이어 한다.
    private var picksMac: Bool {
        guard !plop.work.peers.isEmpty else { return false }
        return switch pen.target {
        case .home, .new, .room: true
        default: false
        }
    }

    private func type(_ mark: String) {
        if let last = pen.text.last, !last.isWhitespace { pen.text += " " }
        pen.text += mark
        pen.isTyping = true
    }

    private func goBack() { page = .more }
    private func close() { open = false }

    private func run(_ action: () -> Void) {
        open = false
        action()
    }
}

#if os(iOS)
/// 첫 장의 큰 줄. 그림이 유리 동그라미에 담긴다.
private struct PlusLine: View {
    let title: String
    let icon: Icon
    let action: () -> Void

    init(_ title: String, _ icon: Icon, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 15) {
                Glyph(icon, 17, .medium).frame(width: 38, height: 38).glass(Circle())
                Text(title).font(.body.weight(.medium)).lineLimit(1).minimumScaleFactor(0.85)
                Spacer(minLength: 0)
            }
            .foregroundStyle(Tone.strong)
            .padding(.horizontal, 12)
            .frame(minHeight: 56)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
#endif

// MARK: - 다음 장들

struct ProjectPage: View {
    let pen: Pen
    /// 작성칸에서 바로 열면 돌아갈 장이 없다.
    var isRoot = false
    let back: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        Panel(sayOne("프로젝트"), back: isRoot ? nil : back) {
            PanelRow(say("자동"), sub: say("말을 보고 plop 이 정해요"), chosen: pen.project == nil) { choose(nil) }
            PanelLine()
            ForEach(plop.projects.cards.value ?? []) { project in
                PanelRow(project.name, .project, chosen: pen.project == project.name) { choose(project.name) }
            }
        }
        .task { await plop.projects.cards.watch() }
    }

    private func choose(_ name: String?) {
        pen.project = name
        back()
    }
}

/// 이 말을 어느 컴퓨터에서 할지. 붙여 둔 컴퓨터가 있을 때만 열린다.
private struct WorkMacPage: View {
    let pen: Pen
    let back: () -> Void
    let done: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        Panel(say("어느 컴퓨터에서"), back: back) {
            PanelRow(say("이 컴퓨터"), chosen: pen.mac == nil) { choose(nil) }
            PanelRow(say("덜 바쁜 데서"), sub: say("하는 일이 적은 컴퓨터를 plop 이 골라요"), chosen: pen.mac == Line.anyMac) { choose(Line.anyMac) }
            PanelLine()
            ForEach(plop.work.peers) { peer in
                PanelRow(peer.name, sub: peer.isOnline ? nil : say("지금 닿지 않아요"), chosen: pen.mac == peer.name) { choose(peer.name) }
                    .disabled(!peer.isOnline)
            }
            Hint(say("다른 컴퓨터에 맡기면 스레드와 결과도 그 컴퓨터의 plop 에 생겨요.")).padding(10)
        }
    }

    private func choose(_ mac: String?) {
        pen.mac = mac
        // 폴더는 이 컴퓨터의 것이다
        if mac != nil { pen.folder = nil }
        done()
    }
}

extension Pen {
    var macName: String? { mac == Line.anyMac ? say("덜 바쁜 데서") : mac }
}

struct FolderPage: View {
    let pen: Pen
    let thread: Int?
    let back: (() -> Void)?
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var words = ""
    @State private var found: [WorkFolder]?

    var body: some View {
        Panel(say("작업 폴더"), back: back) {
            Field($words, say("Mac 폴더 검색"), .search).padding(.horizontal, 4).padding(.bottom, 6)
            PanelRow(say("자동 찾기"), sub: say("말을 보고 plop 이 정해요"), chosen: pen.folder == nil) {
                pen.folder = nil
                done()
            }
            PanelLine()
            if let found {
                ForEach(found) { folder in
                    PanelRow(folder.name, .folder, sub: folder.kind, chosen: pen.folder == folder) {
                        pen.folder = folder
                        done()
                    }
                }
                if found.isEmpty { Hint(words.isEmpty ? say("폴더 이름을 적으면 찾아요") : say("맞는 폴더가 없어요")).padding(10) }
            } else {
                SkeletonRows(3, tall: false)
            }
        }
        .task(id: words) {
            if !words.isEmpty { try? await Task.sleep(for: .milliseconds(200)) }
            guard !Task.isCancelled else { return }
            let new = await plop.folders(words, project: pen.project, thread: thread)
            if !Task.isCancelled { found = new }
        }
    }
}

private struct StartPage: View {
    let pen: Pen
    let back: () -> Void
    @Environment(Plop.self) private var plop
    @State private var all: [Start]?

    var body: some View {
        Panel(say("시작하는 곳"), back: back) {
            if let all {
                ForEach(all) { start in
                    PanelRow(start.name, sub: start.line, chosen: pen.start == start || pen.start == nil && start.isUsual) {
                        pen.start = start.isUsual ? nil : start
                        back()
                    }
                }
            } else {
                SkeletonRows(3)
            }
        }
        .task { all = await plop.starts() }
    }
}

private extension Start {
    var line: String? {
        switch way {
        case .fresh: say("원본은 그대로 두고 따로 고쳐요")
        case .direct: say("가지를 만들지 않아요")
        case .reuse(_, let branch): branch
        }
    }
}

private struct GoalPage: View {
    let thread: Int
    let back: () -> Void
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var words = ""

    var body: some View {
        Panel(say("끝의 기준"), back: back) {
            VStack(alignment: .leading, spacing: Space.small) {
                Hint(say("무엇이 되면 끝난 것인지 적어 두면, 맡은 AI 가 그것을 확인하고 끝내요."))
                Editor($words, say("시험이 모두 통과한다"), lines: 2...5, step: .row)
                    .padding(10)
                    .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
                HStack {
                    Spacer()
                    GlassButton(say("남기기"), nil, .main, size: .small) {
                        plop.set(goal: words, thread: thread)
                        done()
                    }
                }
            }
            .padding(.horizontal, 8)
            .padding(.bottom, 6)
        }
        .task { words = await plop.goal(thread: thread) }
    }
}
