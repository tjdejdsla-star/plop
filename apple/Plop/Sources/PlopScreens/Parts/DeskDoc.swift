#if os(macOS)
import PlopDesign
import SwiftUI

/// Mac 에서 메모와 자동화를 읽는 한 장: 가운데 한 단, 제목과 그 오른쪽의 단추, 묶음들, 맨 아래에 말하는 칸.
struct DeskDoc<Acts: View, Main: View, Dock: View>: View {
    private let title: String
    private let acts: Acts
    private let main: Main
    private let dock: Dock
    @Environment(\.leave) private var leave

    init(
        _ title: String, @ViewBuilder acts: () -> Acts = { EmptyView() }, @ViewBuilder main: () -> Main,
        @ViewBuilder dock: () -> Dock = { EmptyView() }
    ) {
        self.title = title
        self.acts = acts()
        self.main = main()
        self.dock = dock()
    }

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    head
                    main
                }
                .frame(maxWidth: Extent.reading, alignment: .leading)
                .padding(EdgeInsets(top: 44, leading: 28, bottom: 40, trailing: 28))
                .frame(maxWidth: .infinity)
            }
            dock.frame(maxWidth: Extent.reading).padding(.horizontal, 28).padding(.bottom, 18)
        }
        .type(14)
        .foregroundStyle(Tone.text)
        // 목록이 곁에 없는 좁은 창에서만
        .overlay(alignment: .topLeading) { if let leave { DeskButton(.back, say("뒤로"), size: 12, side: 27) { leave() }.padding(8) } }
    }

    private var head: some View {
        HStack(alignment: .top, spacing: 6) {
            Text(title).tracking(-0.5).lineSpacing(4).type(22, .semibold).foregroundStyle(Tone.strong)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.vertical, 2)
                .textSelection(.enabled)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: 12)
            HStack(spacing: 6) { acts }.fixedSize()
        }
        .frame(minHeight: 33)
    }
}

/// 이름과 테두리 하나짜리 묶음. 줄 사이의 선은 스스로 긋고, 줄이 없으면 이름도 없다.
struct DeskRows<Content: View>: View {
    private let title: String?
    private let content: Content

    init(_ title: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        Group(subviews: content) { rows in
            if !rows.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    if let title { DeskRowsName(title).padding(.bottom, 9) }
                    VStack(spacing: 0) {
                        ForEach(rows) { row in
                            if row.id != rows.first?.id { Rectangle().fill(Tone.line).frame(height: 1) }
                            row
                        }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay { RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Tone.line).allowsHitTesting(false) }
                }
                .padding(.top, title == nil ? 16 : 28)
            }
        }
    }
}

struct DeskRowsName: View {
    private let words: String
    init(_ words: String) { self.words = words }

    var body: some View { Text(words).type(12, .medium).foregroundStyle(Tone.faint).padding(.leading, 2).accessibilityAddTraits(.isHeader) }
}

/// 드물게 쓰는 것을 접어 두는 묶음. 이름을 누르면 펴진다.
struct DeskFold<Content: View>: View {
    private let title: String
    private let content: Content
    @State private var isOpen = false

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
        #if DEBUG
        _isOpen = State(initialValue: Trial.showsMore)
        #endif
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { withAnimation(Move.small) { isOpen.toggle() } } label: {
                HStack(spacing: 5) {
                    DeskRowsName(title)
                    Glyph(.down, 8.5, .semibold).foregroundStyle(Tone.faint).rotationEffect(.degrees(isOpen ? 0 : -90))
                }
                .contentShape(Rectangle().inset(by: -6))
            }
            .buttonStyle(DimStyle())
            .accessibilityValue(isOpen ? say("펼침") : say("접힘"))
            if isOpen { DeskRows { content }.padding(.top, -7) }
        }
        .padding(.top, 28)
    }
}

/// 고른 것이 지워졌거나 아직 없을 때의 한 줄.
struct DeskBlank: View {
    private let words: String
    @Environment(\.leave) private var leave
    init(_ words: String) { self.words = words }

    var body: some View {
        Text(words).type(14).foregroundStyle(Tone.muted)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .overlay(alignment: .topLeading) { if let leave { DeskButton(.back, say("뒤로"), size: 12, side: 27) { leave() }.padding(8) } }
    }
}

// MARK: 단추

/// 유리 없는 알약 단추. 으뜸은 먹, 나머지는 옅은 판.
public struct DeskPill: View {
    private let words: String
    private let isMain: Bool
    private let isBig: Bool
    private let action: () -> Void

    /// isBig 은 뜬 창의 단추.
    public init(_ words: String, isMain: Bool = false, isBig: Bool = false, action: @escaping () -> Void) {
        self.words = words
        self.isMain = isMain
        self.isBig = isBig
        self.action = action
    }

    public var body: some View { Button(words, action: action).buttonStyle(DeskPillStyle(isMain: isMain, isBig: isBig)) }
}

private struct DeskPillStyle: ButtonStyle {
    let isMain: Bool
    let isBig: Bool
    @Environment(\.isEnabled) private var enabled
    @Environment(\.accessibilityReduceMotion) private var isCalm

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .type(isBig ? 13.5 : 12.5, .semibold)
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, isBig ? 16 : 13)
            .frame(height: isBig ? 37 : 33)
            .foregroundStyle(isMain ? Tone.page : Tone.text)
            .background(isMain ? Tone.strong : Tone.chosen, in: Capsule())
            .contentShape(Capsule())
            .opacity(!enabled ? 0.36 : configuration.isPressed ? 0.74 : 1)
            .scaleEffect(configuration.isPressed && !isCalm ? 0.975 : 1)
            .animation(isCalm ? nil : .easeOut(duration: 0.14), value: configuration.isPressed)
    }
}

/// 제목 오른쪽의 "…".
struct DeskMore: View {
    private let groups: () -> [[MenuItem]]
    init(_ groups: @escaping () -> [[MenuItem]]) { self.groups = groups }

    var body: some View {
        DeskMenu(say("더 보기"), radius: 10, groups) { Glyph(.dots, 14).frame(width: 33, height: 33) }.fixedSize()
    }
}

/// 먹색 동그라미의 보내기.
struct DeskSend: View {
    private let words: String
    private let isEmpty: Bool
    private let isBusy: Bool
    private let action: () -> Void

    init(_ words: String, isEmpty: Bool, isBusy: Bool, action: @escaping () -> Void) {
        self.words = words
        self.isEmpty = isEmpty
        self.isBusy = isBusy
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            Glyph(.send, 13, .semibold).foregroundStyle(Tone.page)
                .frame(width: 32, height: 32)
                .background(Tone.strong, in: Circle())
                .opacity(isEmpty || isBusy ? 0.4 : 1)
                .contentShape(Circle())
        }
        .buttonStyle(DimStyle())
        .disabled(isEmpty || isBusy)
        .help(words)
        .accessibilityLabel(words)
    }
}

/// 한 장의 맨 아래에서 말하는 칸. `send` 가 거짓이면 적은 글이 그대로 남는다.
struct DeskAsk: View {
    private let hint: String
    private let send: (String) async -> Bool
    @State private var text = ""
    @State private var isBusy = false
    @FocusState private var isTyping: Bool

    init(_ hint: String, send: @escaping (String) async -> Bool) {
        self.hint = hint
        self.send = send
    }

    var body: some View {
        HStack(spacing: 8) {
            TextField(text: $text, prompt: Text(hint).foregroundStyle(Tone.hint)) { Text(hint) }
                .textFieldStyle(.plain)
                .focused($isTyping)
                .onSubmit(go)
                .onExitCommand { isTyping = false }
            DeskSend(say("보내기"), isEmpty: said.isEmpty, isBusy: isBusy, action: go)
        }
        .padding(.leading, 18)
        .padding(.trailing, 8)
        .frame(height: 50)
        .background(Tone.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Tone.edge).allowsHitTesting(false) }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func go() {
        let words = said
        guard !words.isEmpty, !isBusy else { return }
        isBusy = true
        Task {
            if await send(words) { text = "" }
            isBusy = false
            isTyping = true
        }
    }
}

extension View {
    /// 그 자리에서 고치는 칸의 테두리.
    func deskField() -> some View {
        overlay { RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Tone.edge).allowsHitTesting(false) }.padding(.top, 16)
    }
}
#endif
