import PlopDesign
import SwiftUI

/// 코드 한 덩이. 길면 앞부분만 보이고, 펼친 뒤에도 아주 길면 제 칸 안에서 굴린다.
struct CodeBlock: View {
    let code: Block.Code
    let hits: [Finder.Hit]
    let current: Finder.Hit?

    @Environment(\.setting) private var setting
    @State private var whole = false
    @State private var sheet = Kept<CodeSheet.Key, CodeSheet>()

    private static let most = 24, first = 18, tall = 400
    private var lines: Int { code.text.utf8.count { $0 == Sign.newline } + 1 }
    private static let pad: CGFloat = 16

    var body: some View {
        let count = lines, folded = !whole && count > Self.most && !setting.flat
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text(Self.name(code.language) ?? "Plaintext").font(setting.label.font).foregroundStyle(setting.look.faint).accessibilityHidden(true)
                Spacer(minLength: 8)
                if !code.open { CopyButton(text: code.text) }
            }
            .padding(.horizontal, Self.pad).padding(.top, 12).padding(.bottom, 4)
            if whole, count > Self.tall {
                CodeWindow(code: code, setting: setting, pad: Self.pad, hits: hits, current: current)
            } else {
                let key = CodeSheet.Key(text: code.text, language: code.language, setting: setting, hits: hits, current: current, most: folded ? Self.first : nil)
                CodeRows(sheet: sheet(key) { CodeSheet(key) }, pad: Self.pad)
            }
            if folded { More(Words.all(count)) { whole = true }.padding(.horizontal, Self.pad).padding(.bottom, Self.pad) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(setting.look.fill)
        .clipShape(.rect(cornerRadius: setting.look.radius))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Words.code(Self.name(code.language) ?? "", count))
        .onChange(of: current, initial: true) { if let current, hits.contains(current), current.place >= Self.first { whole = true } }
    }

    /// 읽는 사람이 아는 이름. 모르는 말은 적힌 그대로.
    static func name(_ language: String?) -> String? {
        guard let language, !language.isEmpty else { return nil }
        let known = [
            "js": "JavaScript", "javascript": "JavaScript", "jsx": "JavaScript", "ts": "TypeScript", "typescript": "TypeScript", "tsx": "TypeScript", "py": "Python", "python": "Python",
            "sh": "Shell", "bash": "Shell", "zsh": "Shell", "shell": "Shell", "console": "Shell", "rs": "Rust", "rust": "Rust", "rb": "Ruby", "kt": "Kotlin", "cs": "C#", "cpp": "C++", "objc": "Objective-C",
            "html": "HTML", "css": "CSS", "json": "JSON", "yaml": "YAML", "yml": "YAML", "toml": "TOML", "xml": "XML", "sql": "SQL", "md": "Markdown", "markdown": "Markdown", "php": "PHP", "diff": "바뀐 줄",
        ]
        if ["text", "txt", "plain", "plaintext"].contains(language.lowercased()) { return nil }
        return known[language.lowercased()] ?? language.prefix(1).uppercased() + language.dropFirst()
    }
}

private struct CodeRows: View {
    let sheet: CodeSheet
    let pad: CGFloat
    @Environment(\.setting) private var setting

    var body: some View {
        if setting.flat {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(sheet.chunks) { Text($0.text.plain(setting)).line(setting.codeLine, setting.mono) }
            }
            .padding(.horizontal, pad).padding(.top, 4).padding(.bottom, 13)
        } else {
            Sideways {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(sheet.chunks) { MonoBox(text: $0.text, wide: sheet.width) }
                }
                .padding(.horizontal, pad).padding(.top, 4).padding(.bottom, 13)
            }
        }
    }
}

/// 수백 줄이 넘는 코드. 화면 밖에서 준비하고, 보이는 줄만 앉힌다.
private struct CodeWindow: View {
    let code: Block.Code
    let setting: Setting
    let pad: CGFloat
    let hits: [Finder.Hit]
    let current: Finder.Hit?
    @Environment(\.finder) private var finder
    @State private var sheet: CodeSheet?

    var body: some View {
        ScrollView([.vertical, .horizontal]) {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(sheet?.chunks ?? []) { MonoBox(text: $0.text, wide: sheet?.width).padding(.horizontal, pad) }
            }
            .scrollTargetLayout()
            .frame(minWidth: sheet.map { $0.width + pad * 2 }, alignment: .leading)
            .padding(.vertical, pad)
        }
        .goes(to: goal, turn: sheet == nil ? nil : finder?.turn)
        .frame(height: 520)
        .task(id: Key(code: code, setting: setting, hits: hits, current: current)) {
            sheet = await Self.make(.init(text: code.text, language: code.language, setting: setting, hits: hits, current: current, most: nil))
        }
    }

    /// 지금 보는 찾은 글이 든 토막.
    private var goal: Int? {
        guard let current, hits.contains(current) else { return nil }
        return current.place / CodeSheet.step * CodeSheet.step
    }

    private struct Key: Equatable {
        let code: Block.Code
        let setting: Setting
        let hits: [Finder.Hit]
        let current: Finder.Hit?
    }

    @concurrent nonisolated private static func make(_ key: CodeSheet.Key) async -> CodeSheet { CodeSheet(key) }
}

/// 복사 단추. 누르면 잠깐 확인 표시로 바뀐다.
struct CopyButton: View {
    let text: String
    @Environment(\.setting) private var setting
    @Environment(\.errands) private var acts
    @State private var done = 0
    @Environment(\.thud) private var thud

    var body: some View {
        Button {
            Native.copy(text)
            acts.copied()
            thud()
            done += 1
        } label: {
            HStack(spacing: 4) {
                Image(systemName: done > 0 ? "checkmark" : "doc.on.doc").font(.system(size: setting.small - 0.5, weight: .medium)).contentTransition(.symbolEffect(.replace))
                Text(done > 0 ? Words.copied : Words.copy).font(setting.label.font)
            }
            .foregroundStyle(done > 0 ? setting.look.ink : setting.look.faint)
            .padding(.horizontal, 6).padding(.vertical, 4)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .task(id: done) {
            guard done > 0 else { return }
            try? await Task.sleep(for: .seconds(1.4))
            if !Task.isCancelled { done = 0 }
        }
    }
}

/// 접힌 것을 펼치는 작은 단추.
struct More: View {
    let title: String
    let action: () -> Void
    @Environment(\.setting) private var setting
    @Environment(\.thud) private var thud

    init(_ title: String, action: @escaping () -> Void) {
        self.title = title
        self.action = action
    }

    var body: some View {
        if setting.flat {
            Button { thud(); action() } label: { label.foregroundStyle(setting.look.soft).padding(.vertical, 4).contentShape(.rect) }.buttonStyle(.plain)
        } else {
            Button { thud(); action() } label: { label.foregroundStyle(setting.look.text) }.buttonStyle(.glass)
        }
    }

    private var label: some View { Text(title).font(setting.face(setting.small + 0.5, .medium).font) }
}
