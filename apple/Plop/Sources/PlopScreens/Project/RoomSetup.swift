import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 프로젝트의 설정: 작업 폴더, 켜 보기, 권한과 도구의 바탕값, 이름과 지우기.
struct RoomSetup: View {
    let name: String
    let rename: (String) -> Void
    let gone: () -> Void
    @Environment(Plop.self) private var plop
    @State private var renaming = false

    init(name: String, rename: @escaping (String) -> Void, gone: @escaping () -> Void) {
        self.name = name
        self.rename = rename
        self.gone = gone
    }

    var body: some View {
        Column(gap: Space.group) {
            RoomFolders(name: name)
            RoomRuns(name: name)
            RoomDefaults(name: name)
            SettingGroup(icons: true) {
                if renaming {
                    RenameField(name) { renaming = false } save: { rename($0) }.padding(.horizontal, Space.medium)
                } else {
                    Row(say("이름 바꾸기"), .rename, note: name, action: { renaming = true })
                }
                SwitchRow(say("고정"), Binding { isPinned } set: { plop.pin(project: name, $0) }, .pin)
                Row(say("프로젝트 지우기"), .trash, sub: say("스레드도 함께 지워요. 최근 삭제된 항목에서 되살릴 수 있어요"), action: {
                    plop.delete(project: name)
                    gone()
                })
            }
        }
        // 아직 보일 것이 없는 구획은 스스로 자료를 부르지 못한다
        // 폴더가 없으면 켜 볼 것도 없다(본체는 404 로 답한다)
        .task(id: hasFolder) { if hasFolder { await plop.projects.scripts(name).watch() } }
        .task { await plop.projects.ports().watch() }
    }

    private var hasFolder: Bool { plop.projects.bounds(name).value?.items.isEmpty == false }
    private var isPinned: Bool { plop.projects.cards.value?.first { $0.name == name }?.isPinned ?? false }
}

/// 묶인 작업 폴더. 첫째 폴더에서 일한다.
private struct RoomFolders: View {
    private enum Adding { case folder, gitHub }

    let name: String
    @Environment(Plop.self) private var plop
    @State private var adding: Adding?
    @State private var address = ""
    @State private var cloning = false

    var body: some View {
        Loaded(plop.projects.bounds(name)) { bounds in
            VStack(alignment: .leading, spacing: Space.small) {
                SettingGroup(say("작업 폴더"), hint: bounds.items.isEmpty ? say("폴더를 묶으면 AI 가 그 폴더의 파일을 보고 고쳐요") : nil, icons: true) {
                    ForEach(bounds.items) { item in
                        Row(item.name, .folder, sub: item.isRepository ? say("변경 기록이 있는 폴더") : nil, action: nil) {
                            GlassButton(.close, say("떼기"), size: .small) { plop.unbind(item, from: name) }
                        }
                    }
                    Row(say("폴더 더하기"), .plus, action: { flip(.folder) })
                    Row(say("GitHub 에서 가져오기"), .link, action: { flip(.gitHub) })
                }
                adder
            }
        } wait: {
            Skeleton(height: 120, radius: Round.large)
        }
    }

    @ViewBuilder private var adder: some View {
        switch adding {
        case .folder:
            Card {
                FolderPicker(project: name) { nook in
                    plop.bind(nook.path, to: name)
                    adding = nil
                }
            }
        case .gitHub:
            Card {
                VStack(alignment: .leading, spacing: Space.medium) {
                    Field($address, say("저장소 주소나 사용자/저장소"), .link, done: clone)
                    HStack {
                        if cloning { Hint(say("받아 오고 있어요. 큰 저장소는 몇 분 걸려요")) }
                        Spacer(minLength: 0)
                        GlassButton(say("가져오기"), nil, .main, size: .small, action: clone).disabled(address.isEmpty || cloning)
                    }
                }
            }
        case nil: EmptyView()
        }
    }

    private func flip(_ new: Adding) { withAnimation(Move.small) { adding = adding == new ? nil : new } }

    private func clone() {
        guard !cloning, !address.isEmpty else { return }
        cloning = true
        Task {
            if await plop.clone(address.trimmingCharacters(in: .whitespacesAndNewlines), into: name) {
                adding = nil
                address = ""
            }
            cloning = false
        }
    }
}

/// 켜 보기. 폴더에 적혀 있는 것을 켜고, 켜진 것은 주소를 열거나 끈다.
private struct RoomRuns: View {
    let name: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @Environment(\.openURL) private var open
    @State private var starting: String?
    /// 여기서 켠 것이 도는 터미널.
    @State private var mine: [String: String] = [:]

    var body: some View {
        if let scripts = plop.projects.scripts(name).value, !scripts.isEmpty {
            SettingGroup(say("켜 보기"), hint: say("이 컴퓨터에서만 켜져요. 켠 뒤에는 브라우저로 열어 볼 수 있어요"), icons: true) {
                ForEach(running) { live($0) }
                ForEach(scripts) { script in line(script) }
            }
        }
    }

    private var running: [Served] {
        let terminals = Set(mine.values)
        return (plop.projects.ports().value ?? []).filter { port in port.terminal.map { terminals.contains($0) } ?? (port.isMine && port.title == name) }
    }

    private func live(_ port: Served) -> some View {
        Row(port.title ?? port.program, .web, sub: say("켜져 있어요"), action: nil) {
            HStack(spacing: Space.small) {
                if let url = port.url { GlassButton(say("열기"), .open, size: .small) { open(url) } }
                GlassButton(say("끄기"), .stop, size: .small) { plop.stop(port) }
            }
        }
    }

    private func line(_ script: Script) -> some View {
        Row(script.name, script.isPreview ? .web : .text, sub: script.name == script.id ? nil : script.id, action: nil) {
            if let terminal = mine[script.id] {
                GlassButton(say("진행 보기"), size: .small) { go(.terminal(terminal)) }
            } else {
                GlassButton(starting == script.id ? say("켜는 중") : say("켜기"), size: .small) { start(script.id) }.disabled(starting != nil)
            }
        }
    }

    private func start(_ script: String) {
        starting = script
        Task {
            if let terminal = await plop.run(script, in: name) { mine[script] = terminal }
            starting = nil
        }
    }
}

private extension Script {
    var isPreview: Bool { ["dev", "start", "serve", "preview"].contains(id) }

    /// 흔한 것은 무엇을 하는지로 부른다.
    var name: String {
        switch id {
        case "dev", "start", "serve", "preview": say("미리 보기")
        case "test": say("시험 돌리기")
        case "build": say("완성본 만들기")
        default: id
        }
    }
}

/// 이 프로젝트의 일만 다르게: 권한과 도구.
private struct RoomDefaults: View {
    let name: String
    @Environment(Plop.self) private var plop

    var body: some View {
        let permission = plop.settings.permission.value
        VStack(alignment: .leading, spacing: Space.group) {
            SettingGroup(say("이 프로젝트의 일"), hint: say("정하지 않으면 전체 설정을 따라요")) {
                if let rules = plop.projects.rules(name).value {
                    ValueRow(say("먼저 맡을 AI"), Binding { rules.engine } set: { plop.set(rule: .engine($0), for: name) }, seats(rules.engine))
                }
                ValueRow(
                    say("권한"), Binding { permission?.projects[name] } set: { plop.set(level: $0, for: .project(name)) },
                    [Choice(Level?.none, say("전체를 따르기"), sub: permission?.level.name)] + Level.allCases.map { Choice($0, $0.name, sub: $0.line) })
            }
            if let kit = plop.projects.kit(name).value, !kit.tools.isEmpty || !kit.links.isEmpty { tools(kit) }
        }
        .task { await plop.settings.permission.watch() }
        .task { await plop.projects.kit(name).watch() }
        .task { await plop.projects.rules(name).watch() }
        .task { await plop.settings.engines.watch() }
    }

    /// 손으로 적어 둔 모델("gemini:모델")이나 지금 쉬는 AI 여도 고른 것은 목록에 남긴다.
    private func seats(_ now: String?) -> [Choice<String?>] {
        let engines = plop.settings.engines.value?.all.filter { $0.link == .ready && !$0.isHidden } ?? []
        var all = [Choice(String?.none, say("알아서"), sub: say("일에 맞는 AI 를 plop 이 골라요"))] + engines.map { Choice(String?($0.id), $0.name) }
        if let now, !engines.contains(where: { $0.id == now }) { all.append(Choice(now, [AI(engine: now)?.name, now].compactMap(\.self).joined(separator: " · "))) }
        return all
    }

    private func tools(_ kit: Kit) -> some View {
        SettingGroup(say("도구"), hint: kit.line) {
            ForEach(kit.tools) { tool in
                ValueRow(
                    tool.id, Binding { tool.state } set: { plop.set(tool: tool.id, $0, for: name) }, Kit.State.allCases.map { Choice($0, $0.name) }, sub: tool.about)
            }
            ForEach(kit.links) { link in
                SwitchRow(link.id, Binding { link.state == .on } set: { plop.set(link: link.id, on: $0, for: name) }, sub: link.about)
            }
        }
    }
}
