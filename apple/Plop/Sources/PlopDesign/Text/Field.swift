import SwiftUI

/// 한 줄 입력칸. `Field($name, "이름")`, 찾기는 `Field($word, "찾기", .search)`
public struct Field: View {
    private let hint: String
    private let icon: Icon?
    private let secret: Bool
    private let problem: String?
    private let done: () -> Void
    @Binding private var text: String
    @Binding private var focus: Bool
    @FocusState private var typing: Bool

    /// problem 이 있으면 칸 아래에 무엇이 잘못됐는지 적는다. secret 은 열쇠와 비밀번호. focus 로 바깥에서 초점을 옮긴다.
    public init(
        _ text: Binding<String>, _ hint: String, _ icon: Icon? = nil, secret: Bool = false,
        problem: String? = nil, focus: Binding<Bool>? = nil, done: @escaping () -> Void = {}
    ) {
        _text = text
        self.hint = hint
        self.icon = icon
        self.secret = secret
        self.problem = problem
        self.done = done
        _focus = focus ?? .constant(false)
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: Space.small) {
                if let icon { Glyph(icon, pick(13, 16)).foregroundStyle(Tone.faint) }
                input
                if !text.isEmpty, isSearch { ClearButton($text) }
            }
            .padding(.horizontal, pick(10, 14))
            .frame(minHeight: pick(32, isSearch ? 44 : 46))
            .background(isSearch ? Tone.fill : Tone.card, in: shape)
            .overlay { shape.strokeBorder(problem == nil ? Tone.edge : Tone.muted, lineWidth: 1).opacity((typing && isMac) || isSearch ? 0 : 1) }
            .focusRing(typing && !isSearch, shape)
            .contentShape(shape)
            .onTapGesture { typing = true }
            if let problem { Hint(problem) }
        }
    }

    private var input: some View {
        Group {
            if secret { SecureField(text: $text, prompt: prompt) { Text(hint) } } else { TextField(text: $text, prompt: prompt) { Text(hint) } }
        }
        .textFieldStyle(.plain)
        // 시스템의 파란 테두리까지 겹치지 않게 테두리는 `focusRing` 하나만
        .focusEffectDisabled()
        .type(pick(.row, .body))
        .foregroundStyle(Tone.strong)
        .focused($typing)
        .onChange(of: focus) { if focus != typing { typing = focus } }
        // 아직 창에 놓이지 않은 칸이 커서를 달라고 하면 Mac 은 창의 첫 입력칸에 준다. 놓인 다음에 달라고 한다
        .task {
            guard focus else { return }
            try? await Task.sleep(for: .milliseconds(16))
            typing = true
        }
        .onChange(of: typing) { if focus != typing { focus = typing } }
        .onSubmit(done)
    }

    private var prompt: Text { Text(hint).foregroundStyle(Tone.hint) }

    /// 찾는 칸은 테두리 없이 회색 자리로 둔다.
    private var isSearch: Bool { icon == .search }
    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: pick(10, 14), style: .continuous) }
}

/// 찾는 칸의 글을 한 번에 지운다.
struct ClearButton: View {
    @Binding private var text: String

    init(_ text: Binding<String>) { _text = text }

    var body: some View {
        Button { text = "" } label: {
            Image(systemName: "xmark.circle.fill")
                .font(.system(size: pick(14, 17), weight: pick(.medium, .regular)))
                .foregroundStyle(pick(Tone.muted, Tone.trace))
                // Mac 에서는 모양만 넓혀서는 눌리지 않는다. 자리를 넓혀 두고 바깥에서 되돌린다
                .padding(10)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(-10)
        .accessibilityLabel(String(localized: "지우기", bundle: .module))
    }
}

public extension View {
    /// 글을 쓰거나 글쇠로 고르는 자리의 테두리. 무채색이고 크기를 바꾸지 않는다. 글쇠로 옮겨 다니는 Mac 에만 보인다.
    func focusRing<S: InsettableShape>(_ on: Bool, _ shape: S) -> some View {
        overlay {
            shape.inset(by: -1.5).stroke(Tone.strong.opacity(0.5), lineWidth: 1.5)
                .opacity(on && isMac ? 1 : 0)
                .animation(Move.small, value: on)
                .allowsHitTesting(false)
        }
    }
}
