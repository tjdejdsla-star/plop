import PhotosUI
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 칸 왼쪽의 `+`. 늘 보이지 않는 것은 모두 여기에 있다.
struct AddButton: View {
    let pen: Pen
    let plop: Plop
    let chat: OpenChat?
    let listen: () -> Void
    @State private var open = false
    @State private var picker: Picker?
    @State private var photos: [PhotosPickerItem] = []

    enum Picker { case photos, shots, files, camera }

    var body: some View {
        GlassButton(.plus, say("더하기"), filled: open) { open.toggle() }
            .popup($open) { AddMenu(pen: pen, plop: plop, chat: chat, open: $open, pick: { picker = $0 }, listen: listen) }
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
    enum Page { case main, project, folder, start, goal, mac, issues }

    let pen: Pen
    let plop: Plop
    let chat: OpenChat?
    @Binding var open: Bool
    let pick: (AddButton.Picker) -> Void
    let listen: () -> Void
    @State private var page = Page.main

    var body: some View {
        switch page {
        case .main: main
        case .project: ProjectPage(pen: pen, back: goBack)
        case .folder: FolderPage(pen: pen, thread: chat?.id, back: goBack, done: close)
        case .start: StartPage(pen: pen, back: goBack)
        case .issues: IssuePicker(pen: pen, back: goBack, done: close)
        case .goal: if let chat { GoalPage(thread: chat.id, back: goBack, done: close) }
        case .mac: WorkMacPage(pen: pen, back: goBack, done: close)
        }
    }

    private var main: some View {
        Panel {
            media
            PanelLine()
            PanelRow(say("말로 쓰기"), .mic) { run(listen) }
            PanelRow(say("가리키기"), .link, note: "@") { run { type("@") } }
            PanelRow(say("자주 쓰는 말"), .talk, note: "/") { run { pen.text = "/"; pen.isTyping = true } }
            PanelLine()
            PanelRow(say("묻기만"), .talk, chosen: pen.mode == .ask) { run { pen.mode = pen.mode == .ask ? .auto : .ask } }
            PanelRow(say("일로 맡기기"), .work, chosen: pen.mode == .task) { run { pen.mode = pen.mode == .task ? .auto : .task } }
            if picksProject { PanelRow(sayOne("프로젝트"), .project, note: pen.project, opens: true) { page = .project } }
            PanelRow(say("작업 폴더"), .folder, note: pen.folder?.name, opens: true) { page = .folder }
            if picksMac { PanelRow(say("어느 컴퓨터에서"), .mac, note: pen.macName, opens: true) { page = .mac } }
            if plop.settings.depth == .pro {
                PanelLine()
                PanelRow(say("이슈와 PR"), .link, opens: true) { page = .issues }
                PanelRow(say("시작하는 곳"), .move, note: pen.start?.name, opens: true) { page = .start }
                if chat != nil { PanelRow(say("끝의 기준"), .check, opens: true) { page = .goal } }
            }
        }
    }

    @ViewBuilder private var media: some View {
        PanelRow(say("사진"), .photo) { run { pick(.photos) } }
        #if os(iOS)
        PanelRow(say("사진 찍기"), .camera) { run { pick(.camera) } }
        #endif
        PanelRow(say("파일"), .clip) { run { pick(.files) } }
        PanelRow(say("최근 스크린숏"), .mac) {
            #if os(macOS)
            run { Clip(pen: pen, plop: plop).takeLastShot() }
            #else
            run { pick(.shots) }
            #endif
        }
        PanelRow(say("붙여 넣기"), .copy) { run { Clip(pen: pen, plop: plop).takePasteboard() } }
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

    private func goBack() { page = .main }
    private func close() { open = false }

    private func run(_ action: () -> Void) {
        open = false
        action()
    }
}

// MARK: - 다음 장들

struct ProjectPage: View {
    let pen: Pen
    let back: () -> Void
    @Environment(Plop.self) private var plop

    var body: some View {
        Panel(sayOne("프로젝트"), back: back) {
            PanelRow(say("알아서"), sub: say("말을 보고 plop 이 정해요"), chosen: pen.project == nil) { choose(nil) }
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

private struct FolderPage: View {
    let pen: Pen
    let thread: Int?
    let back: () -> Void
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var words = ""
    @State private var found: [WorkFolder]?

    var body: some View {
        Panel(say("작업 폴더"), back: back) {
            Field($words, say("이름으로 찾기"), .search).padding(.horizontal, 4).padding(.bottom, 6)
            PanelRow(say("알아서"), sub: say("말을 보고 plop 이 정해요"), chosen: pen.folder == nil) {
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
