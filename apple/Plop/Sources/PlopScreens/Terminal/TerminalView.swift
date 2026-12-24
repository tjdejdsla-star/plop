import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 작업 폴더의 터미널. 같은 자리에 여럿을 열면 위에 탭이 생긴다.
/// `job-12` 처럼 부르면 그 일의 AI 가 남긴 기록을 보인다.
public struct TerminalView: View {
    private let id: String
    @State private var chosen: String?
    @Environment(\.go) private var go

    public init(_ id: String) {
        self.id = id
    }

    /// 맡긴 일의 기록을 여는 이름.
    public static func record(of job: Int) -> String { "job-\(job)" }

    public var body: some View {
        if id.hasPrefix("job-"), let job = Int(id.dropFirst(4)) {
            JobTape(job: job)
        } else {
            TerminalPage(id: chosen ?? id) { next in
                // Mac 의 살펴보기 칸은 어느 것을 보고 있었는지 기억한다. 아이폰에서는 화면을 쌓지 않고 그 자리에서 바꾼다
                if Term.isMac { go(.terminal(next)) } else { chosen = next }
            }
            .id(chosen ?? id)
        }
    }
}

private struct TerminalPage: View {
    let id: String
    let choose: (String) -> Void
    @State private var session: Term.Session?
    @State private var recipes: [Recipe] = []
    @State private var naming: String?
    @AppStorage(TermSize.key) private var size = Double(Term.Face.usual)
    @Environment(Plop.self) private var plop
    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var scale
    @Environment(\.openURL) private var open

    private var all: [Terminal] { plop.files.terminals.value ?? [] }
    private var mine: Terminal? { all.first { $0.id == id } }
    private var beside: [Terminal] { all.filter { $0.place == mine?.place && ($0.isAlive || $0.id == id) } }

    var body: some View {
        Leaf(mine?.title ?? say("터미널"), .side, width: .infinity) {
            VStack(spacing: 0) {
                if beside.count > 1 { tabs }
                if let session, session.finding != nil { TermFinder(session: session) }
                if naming != nil { namer }
                glass
            }
        } tail: {
            BarButton(.search, say("찾기"), keys: "⌘F") { session?.finding = session?.finding == nil ? "" : nil }
            if recipes.isEmpty { BarButton(.plus, say("새 터미널")) { start(nil) } } else { BarMenu(.plus, say("새 터미널"), fresh) }
            BarMenu(.dots, say("더 보기"), more)
        }
        .task { await plop.files.terminals.watch() }
        .task(id: mine?.place) { if let place = mine?.place { recipes = await plop.files.recipes(in: place) } }
    }

    // MARK: 글 상자

    private var glass: some View {
        ZStack {
            Tone.page
            if let session { TermGlass(session: session, isDark: scheme == .dark, size: size).opacity(session.isReady ? 1 : 0) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: .bottom) { if let session { TermNotice(session: session) { start(nil) } } }
        .modifier(KeyBar(session: session))
        .task(id: id) {
            let new = Term.Session(id, plop.files, Term.Face(size: size, scale: scale, isDark: scheme == .dark))
            new.openURL = { open($0) }
            session = new
            await new.listen()
        }
    }

    // MARK: 탭과 메뉴

    private var tabs: some View {
        Chooser(Binding { id } set: { if $0 != id { choose($0) } }, beside.map { Choice($0.id, $0.title) })
            .padding(.horizontal, Space.medium)
            .padding(.vertical, Space.small)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var namer: some View {
        HStack(spacing: Space.small) {
            Field(Binding { naming ?? "" } set: { naming = $0 }, say("이름"), focus: .constant(true), done: rename)
            GlassButton(say("저장"), nil, .main, size: .small, action: rename)
            GlassButton(.close, say("닫기"), size: .small) { naming = nil }
        }
        .padding(.horizontal, Space.medium)
        .padding(.bottom, Space.small)
    }

    private func rename() {
        let name = (naming ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if !name.isEmpty { plop.files.rename(id, name) }
        naming = nil
    }

    private func fresh() -> [[MenuItem]] {
        [
            [MenuItem(say("새 터미널"), .plus) { start(nil) }],
            recipes.map { recipe in MenuItem(recipe.name, .text, sub: recipe.command) { start(recipe.command) } },
        ]
    }

    private func more() -> [[MenuItem]] {
        [
            [MenuItem(say("이름 바꾸기"), .rename) { naming = mine?.title ?? "" }, MenuItem(say("모두 고르기"), .copy) { session?.chooseAll() }],
            [
                MenuItem(say("글자 크게"), .plus) { TermSize.stretch(1.12) }, MenuItem(say("글자 작게"), .down) { TermSize.stretch(1 / 1.12) },
                MenuItem(say("처음 크기로"), .undo) { size = Term.Face.usual },
            ],
            session?.isOver == true ? [] : [MenuItem(say("터미널 닫기"), .close, again: say("돌던 것도 함께 끝나요")) { shut() }],
        ]
    }

    private func start(_ command: String?) {
        let place = mine?.place ?? ""
        Task {
            do throws(Fault) {
                choose(try await plop.files.openTerminal(in: place, run: command, columns: 80, rows: 24).id)
            } catch {
                plop.remark(error.line)
            }
        }
    }

    private func shut() {
        let next = beside.first { $0.id != id }?.id
        plop.files.close(id)
        if let next { choose(next) }
    }
}

/// 터미널의 글자 크기. 이 기기에만 남는다.
enum TermSize {
    static let key = "terminal.size"

    static func stretch(_ by: CGFloat) {
        let kept = UserDefaults.standard
        let now = kept.object(forKey: key) as? Double ?? Term.Face.usual
        kept.set(min(max(now * by, Term.Face.sizes.lowerBound), Term.Face.sizes.upperBound), forKey: key)
    }
}

/// 터미널 위에 뜨는 것 하나: 여러 줄을 붙여 넣기 전의 물음, 또는 끝났다는 말.
private struct TermNotice: View {
    let session: Term.Session
    let again: () -> Void

    var body: some View {
        Group {
            if let words = session.asking { ask(words) } else if session.isOver { over }
        }
        .frame(maxWidth: 460)
        .padding(Space.medium)
        .animation(Move.small, value: session.asking)
        .animation(Move.small, value: session.isOver)
    }

    private func ask(_ words: String) -> some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Text(say("여러 줄을 붙여 넣을까요?")).type(.row, .semibold).foregroundStyle(Tone.strong)
            Text(verbatim: words.trimmingCharacters(in: .newlines))
                .font(.system(size: 12, design: .monospaced)).foregroundStyle(Tone.muted).lineLimit(5)
                .frame(maxWidth: .infinity, alignment: .leading)
            HStack {
                Spacer()
                GlassRow {
                    GlassButton(say("취소"), size: .small) { session.asking = nil }
                    GlassButton(say("붙여 넣기"), nil, .main, size: .small) { session.agree() }
                }
            }
        }
        .padding(Space.large)
        .glass(.bubble)
    }

    private var over: some View {
        HStack(spacing: Space.medium) {
            Text(say("끝난 터미널이에요")).type(.sub, .medium).foregroundStyle(Tone.muted)
            Spacer(minLength: 0)
            GlassButton(say("새로 열기"), size: .small, action: again)
        }
        .padding(.leading, Space.large)
        .padding(.trailing, Space.small)
        .padding(.vertical, Space.small)
        .glass(.bubble)
    }
}

/// 글에서 찾기. 글쇠를 치는 대로 찾고 위아래로 옮겨 다닌다.
private struct TermFinder: View {
    @Bindable var session: Term.Session

    var body: some View {
        HStack(spacing: Space.small) {
            Field(Binding { session.finding ?? "" } set: { session.finding = $0 }, say("찾기"), .search, focus: .constant(true)) { session.step(-1) }
            if session.finding?.isEmpty == false {
                Text(session.matches == 0 ? say("없어요") : "\(session.matchAt + 1)/\(session.matches)").type(.sub).foregroundStyle(Tone.faint).fixedSize()
            }
            GlassGroup {
                GlassButton(.send, say("앞의 것"), size: .small) { session.step(-1) }
                GlassButton(.bottom, say("다음 것"), size: .small) { session.step(1) }
                GlassButton(.close, say("닫기"), size: .small) { session.finding = nil }.keyboardShortcut(.cancelAction)
            }
        }
        .padding(.horizontal, Space.medium)
        .padding(.bottom, Space.small)
    }
}

/// 아이폰의 글쇠 줄: 글자판에 없는 글쇠들. Mac 에는 두지 않는다.
private struct KeyBar: ViewModifier {
    let session: Term.Session?

    func body(content: Content) -> some View {
        #if os(iOS)
        content.bottomBar { if let session, !session.isOver { KeyLine(session: session) } }
        #else
        content
        #endif
    }
}

#if os(iOS)
private struct KeyLine: View {
    let session: Term.Session

    var body: some View {
        GlassPanel(radius: 24) {
            HStack(spacing: 0) {
                ScrollView(.horizontal) { keys.padding(.horizontal, 6) }
                    .scrollIndicators(.hidden)
                    .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
                GlassButton(.clip, say("붙여 넣기"), size: .small) { session.paste(UIPasteboard.general.string ?? "") }
                GlassButton(.keyboard, session.isTyping ? say("글자판 내리기") : say("글자판 올리기"), size: .small, filled: session.isTyping) { session.setTyping(!session.isTyping) }
            }
            .padding(.trailing, 6)
            .frame(height: 48)
        }
        .padding(.horizontal, Extent.barSide)
        .padding(.bottom, Space.small)
        .feel(session.control)
    }

    private var keys: some View {
        HStack(spacing: 2) {
            word("esc") { session.press(.escape) }
            word("tab") { session.press(.tab) }
            word("ctrl", isOn: session.control) { session.control.toggle() }
            arrow(.back, say("왼쪽"), .left)
            arrow(.bottom, say("아래"), .down)
            arrow(.send, say("위"), .up)
            arrow(.next, say("오른쪽"), .right)
            ForEach(["/", "-", "|", "~", "$", "*"], id: \.self) { sign in word(sign) { session.type(sign) } }
        }
    }

    private func word(_ title: String, isOn: Bool = false, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Text(verbatim: title)
                .font(.system(size: 14, weight: .medium, design: .monospaced))
                .foregroundStyle(isOn ? Tone.inverse : Tone.strong)
                .frame(minWidth: 40, minHeight: 36)
                .padding(.horizontal, 3)
                .background(isOn ? Tone.strong : .clear, in: Capsule())
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func arrow(_ icon: Icon, _ words: String, _ key: Term.Key) -> some View {
        Button { session.press(key) } label: { Glyph(icon, 14, .medium).foregroundStyle(Tone.strong).frame(width: 38, height: 36).contentShape(Rectangle()) }
            .buttonStyle(.plain)
            .buttonRepeatBehavior(.enabled)
            .accessibilityLabel(words)
    }
}
#endif
