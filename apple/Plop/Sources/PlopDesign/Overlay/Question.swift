import SwiftUI

/// 화면 가운데에서 한 번 묻는 카드. 아주 넓게 여는 일이나 밖으로 나가는 일처럼 읽고 나서 눌러야 하는 것에만 쓴다.
/// 바깥을 누르거나 esc 로 닫히고, 맨 바깥의 `groundwork()` 가 그린다.
///
///     @Environment(\.ask) private var ask
///     ask("Super 를 켤까요?", "편집과 일반 설치는 바로 해요.", yes: "켜기") { … }
@Observable
public final class Asker {
    struct Question: Identifiable {
        let id = UUID()
        let title: String
        let about: String?
        let yes: String
        let accept: () -> Void
        let cancel: () -> Void
    }

    var now: Question?

    public nonisolated init() {}

    public func callAsFunction(_ title: String, _ about: String? = nil, yes: String, no cancel: @escaping () -> Void = {}, accept: @escaping () -> Void) {
        now = Question(title: title, about: about, yes: yes, accept: accept, cancel: cancel)
    }
}

public extension EnvironmentValues {
    @Entry var ask = Asker()
}

extension View {
    func questions() -> some View { modifier(Questions()) }
}

private struct Questions: ViewModifier {
    @State private var asker = Asker()

    func body(content: Content) -> some View {
        content
            .environment(\.ask, asker)
            .overlay { QuestionLayer(asker: asker) }
    }
}

private struct QuestionLayer: View {
    let asker: Asker

    var body: some View {
        ZStack {
            if let question = asker.now {
                Color.black.opacity(pick(0.16, 0.28)).ignoresSafeArea()
                    .onTapGesture { close(question.cancel) }
                    .accessibilityHidden(true)
                    .transition(.opacity)
                card(question)
                    .accessibilityElement(children: .contain)
                    .accessibilityAddTraits(.isModal)
                    .id(question.id)
                    .transition(.opacity)
            }
        }
        .allowsHitTesting(asker.now != nil)
        .animation(.easeOut(duration: 0.18), value: asker.now?.id)
        .lively(asker.now?.id)
        .feel(asker.now?.id)
    }

    @ViewBuilder private func card(_ question: Asker.Question) -> some View {
        #if os(macOS)
        AskBox(question.title, question.about, yes: question.yes, shape: .bubble) { close(question.accept) } no: { close(question.cancel) }
            .background(Tone.card, in: .bubble)
            .shadow(color: .black.opacity(0.12), radius: 18, y: 6)
            .frame(maxWidth: 520)
            .padding(Space.large)
        #else
        VStack(alignment: .leading, spacing: 8) {
            Text(question.title).type(.body, .semibold, tight: true).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            if let about = question.about, !about.isEmpty {
                Text(about).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 10) {
                button(String(localized: "취소", bundle: .module), .medium) { close(question.cancel) }
                button(question.yes, .semibold, isMain: true) { close(question.accept) }
            }
            .padding(.top, 12)
        }
        .padding(22)
        .frame(maxWidth: 340)
        .background(Tone.card, in: .bubble)
        .shadow(color: .black.opacity(0.18), radius: 24, y: 8)
        .padding(.horizontal, 32)
        #endif
    }

    #if os(iOS)
    private func button(_ words: String, _ weight: Font.Weight, isMain: Bool = false, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(words).type(.value, weight).foregroundStyle(isMain ? Tone.inverse : Tone.strong)
                .frame(maxWidth: .infinity, minHeight: 48)
                .glass(Capsule(), tint: isMain ? Tone.strong : nil, interactive: true)
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
    #endif

    private func close(_ then: () -> Void) {
        asker.now = nil
        then()
    }
}

#if os(macOS)
/// 그 자리에서 한 번 묻는 상자: 굵은 물음과 흐린 한 줄, 오른쪽에 취소와 으뜸 단추. 묻는 묶음 바로 아래에 놓는다.
public struct AskBox<Outline: InsettableShape>: View {
    private let title: String
    private let about: String?
    private let yes: String
    private let shape: Outline
    private let accept: () -> Void
    private let cancel: () -> Void

    public init(
        _ title: String, _ about: String? = nil, yes: String, shape: Outline = RoundedRectangle(cornerRadius: 12, style: .continuous),
        accept: @escaping () -> Void, no cancel: @escaping () -> Void
    ) {
        self.title = title
        self.about = about
        self.yes = yes
        self.shape = shape
        self.accept = accept
        self.cancel = cancel
    }

    public var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).type(.row, .semibold).foregroundStyle(Tone.text)
                if let about, !about.isEmpty {
                    Text(about).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .layoutPriority(1)
            GlassButton(String(localized: "취소", bundle: .module), size: .small, action: cancel).fixedSize().keyboardShortcut(.cancelAction)
            GlassButton(yes, nil, .main, size: .small, action: accept).fixedSize().keyboardShortcut(.defaultAction)
        }
        .environment(\.rowRoom, .card)
        .environment(\.glassRoom, .card)
        .padding(.horizontal, Space.row)
        .padding(.vertical, 12)
        .overlay { shape.strokeBorder(Tone.rule, lineWidth: 1).allowsHitTesting(false) }
        .transition(.opacity)
    }
}
#endif
