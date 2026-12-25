import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 이 프로젝트의 일에 늘 건네는 것: 기억 한 장, 일하는 규칙, 폴더에 있는 AI 안내 글.
struct RoomKnow: View {
    let name: String
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var guides: [String] = []

    /// AI 들이 폴더에서 스스로 찾아 읽는 글.
    private static let known = ["CLAUDE.md", "AGENTS.md", "GEMINI.md"]

    var body: some View {
        Column(gap: Space.group) {
            RoomMemory(name: name)
            RoomRules(name: name)
            if !guides.isEmpty {
                SettingGroup(say("폴더에 있는 안내 글"), hint: say("AI 가 이 폴더에서 일할 때 스스로 읽는 글이에요"), icons: true) {
                    ForEach(guides, id: \.self) { guide in
                        Row(guide, .rich, opens: true, action: { go(.page(guide, in: Root.project(name).text)) })
                    }
                }
            }
        }
        .task {
            let bounds = plop.projects.bounds(name)
            await bounds.settle()
            guard bounds.value?.items.isEmpty == false else { return }
            let tree = plop.files.tree(Root.project(name).text)
            await tree.load()
            guides = Self.known.filter(tree.has)
        }
    }
}

/// 기억 한 장. plop 이 스스로 적기도 하고 사람이 고치기도 한다.
private struct RoomMemory: View {
    let name: String
    @Environment(Plop.self) private var plop

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            #if os(macOS)
            SectionHead(say("기억")).padding(.horizontal, Space.card)
            #endif
            Loaded(plop.settings.sheets) { sheets in
                if let sheet = sheets.first(where: { !$0.isMe && $0.title == name }) {
                    SheetEditor(id: sheet.id)
                } else {
                    Card { Hint(say("아직 기억이 없어요. 이 프로젝트에서 일을 하면 여기에 모여요.")) }
                }
            } wait: {
                Skeleton(height: 120, radius: Round.large)
            }
        }
    }
}

/// 기억 한 장을 고치는 칸. 다른 데서 먼저 고쳤으면 덮지 않고 묻는다.
struct SheetEditor: View {
    let id: String
    @Environment(Plop.self) private var plop

    var body: some View {
        Loaded(plop.settings.sheet(id)) { sheet in
            SheetPaper(sheet: sheet).id(sheet.version)
        } wait: {
            Skeleton(height: 120, radius: Round.large)
        }
    }
}

private struct SheetPaper: View {
    let sheet: Sheet
    @Environment(Plop.self) private var plop
    @State private var text: String
    @State private var isBehind = false
    @State private var saving = false

    init(sheet: Sheet) {
        self.sheet = sheet
        _text = State(initialValue: sheet.text ?? "")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Card {
                VStack(alignment: .leading, spacing: Space.medium) {
                    Editor($text, say("기억해 둘 것을 한 줄에 하나씩 적어 주세요"), lines: 4...16, step: .row)
                    if isBehind {
                        Confirm(say("다른 데서 먼저 바뀌었어요"), yes: say("내 것으로 남기기")) { save(over: true) } no: { plop.settings.sheet(sheet.id).refresh() }
                    } else if text != sheet.text ?? "" {
                        HStack {
                            Spacer()
                            GlassButton(say("되돌리기"), size: .small) { text = sheet.text ?? "" }
                            GlassButton(say("남기기"), nil, .main, size: .small) { save() }.disabled(saving)
                        }
                    }
                }
            }
            if let hint = sheet.hint { Hint(hint).padding(.horizontal, pick(Space.card, 0)) }
        }
    }

    private func save(over: Bool = false) {
        saving = true
        Task {
            do throws(Fault) {
                try await plop.revise(sheet: sheet, text, over: over)
                isBehind = false
            } catch .refused(status: 409, say: _) {
                isBehind = true
            } catch {
                plop.remark(error.line)
            }
            saving = false
        }
    }
}

/// 일하는 규칙. 비워 두면 저장소에 적힌 대로 한다.
private struct RoomRules: View {
    let name: String
    @Environment(Plop.self) private var plop

    var body: some View {
        Loaded(plop.projects.rules(name)) { rules in
            SettingGroup(say("일하는 규칙"), hint: rules.fault ?? say("이 프로젝트에서 하는 일마다 AI 에게 건네요")) {
                RuleRow(title: say("시작하기 전에 돌릴 명령"), hint: "npm install", value: rules.setup.joined(separator: "\n"), isLong: true) {
                    plop.set(rule: .setup(Self.lines($0)), for: name)
                }
                RuleRow(title: say("일하는 자리마다 함께 쓸 파일"), hint: ".env.example", value: rules.shared.joined(separator: "\n"), isLong: true) {
                    plop.set(rule: .shared(Self.lines($0)), for: name)
                }
                RuleRow(title: say("브랜치 이름 앞에 붙일 말"), hint: "plop/", value: rules.prefix ?? "", isLong: false) {
                    plop.set(rule: .prefix($0), for: name)
                }
                RuleRow(title: say("커밋 첫 줄의 꼴"), hint: "feat: {title}", value: rules.commit ?? "", isLong: false) {
                    plop.set(rule: .commit($0), for: name)
                }
                SwitchRow(say("끝나면 GitHub 에 올릴지 묻기"), Binding { rules.asksPull } set: { plop.set(rule: .asksPull($0), for: name) })
            }
        } wait: {
            Skeleton(height: 200, radius: Round.large)
        }
    }

    private static func lines(_ text: String) -> [String] {
        text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }
}

/// 규칙 하나. 누르면 그 자리에서 적는 칸이 열린다.
private struct RuleRow: View {
    let title: String
    let hint: String
    let value: String
    let isLong: Bool
    let save: (String) -> Task<Bool, Never>
    @State private var text = ""
    @State private var isOpen = false

    var body: some View {
        VStack(spacing: 0) {
            Row(title, sub: value.isEmpty ? say("정하지 않음") : value.split(whereSeparator: \.isNewline).joined(separator: ", "), action: toggle) {
                EmptyView()
            } tail: {
                Glyph(.down, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(isOpen ? 180 : 0))
            }
            if isOpen {
                VStack(alignment: .trailing, spacing: Space.small) {
                    if isLong {
                        Editor($text, hint, lines: 2...8, step: .row).padding(Space.medium).background(Tone.fill, in: RoundedRectangle(cornerRadius: Round.medium))
                    } else {
                        Field($text, hint, done: keep)
                    }
                    GlassButton(say("남기기"), nil, .main, size: .small, action: keep).disabled(text == value)
                }
                .padding(.horizontal, Space.card)
                .padding(.bottom, Space.medium)
            }
        }
    }

    private func toggle() {
        text = value
        withAnimation(Move.small) { isOpen.toggle() }
    }

    private func keep() {
        let new = text.trimmingCharacters(in: .whitespacesAndNewlines)
        // 받아 주지 않은 글은 고칠 수 있게 그대로 열어 둔다
        Task {
            if new != value { guard await save(new).value else { return } }
            withAnimation(Move.small) { isOpen = false }
        }
    }
}
