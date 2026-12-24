#if os(iOS)
import PlopDesign
import SwiftUI

/// 화면이 열리기 앞과 끊긴 뒤: 기다림, 암호, 이을 수 없는 까닭.
struct FarGate: View {
    let sight: Far.Sight
    @Environment(\.openURL) private var openURL

    var body: some View {
        switch sight.phase {
        case .joining(let words): FarWait(words: words)
        case .login(let why): FarLogin(sight: sight, why: why)
        case .lost(let lost):
            GateBox {
                title(lost.title)
                if let sub = lost.sub { Text(sub).type(.sub).foregroundStyle(Tone.faint) }
                if lost.needsTailscale {
                    GateButton(say("Tailscale 열기"), isMain: false) { openURL(URL(string: "https://apps.apple.com/app/tailscale/id1470499037")!) }
                }
                if lost.canRetry { again }
            }
        case .ended:
            GateBox {
                title(say("연결을 끊었어요"))
                again
            }
        case .live: EmptyView()
        }
    }

    private func title(_ words: String) -> some View { Text(words).type(.ask).foregroundStyle(Tone.strong) }
    private var again: some View { GateButton(say("다시 연결")) { Task { await sight.retry() } } }
}

private struct FarWait: View {
    let words: String

    var body: some View {
        GateBox {
            HStack(spacing: 10) {
                ProgressView().controlSize(.small).tint(Tone.faint)
                Text(words).type(.plain).foregroundStyle(Tone.strong)
            }
            .accessibilityElement(children: .combine)
        }
    }
}

private struct FarLogin: View {
    let sight: Far.Sight
    let why: String?
    @State private var user = ""
    @State private var password = ""
    @FocusState private var isTyping: Bool

    private var isReady: Bool { !password.isEmpty && !user.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        GateBox {
            Text(say("Mac 암호를 넣어 주세요")).type(.ask).foregroundStyle(Tone.strong)
            Text(why ?? say("Mac 에 로그인할 때 쓰는 이름과 암호예요.")).type(.sub).foregroundStyle(Tone.faint)
            VStack(spacing: 8) {
                // 이름은 Mac 이 알려 준다. 모르거나 틀렸을 때만 적게 한다
                if sight.user.isEmpty || why != nil {
                    TextField(say("Mac 사용자 이름"), text: $user)
                        .textContentType(.username)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .modifier(GateField())
                }
                SecureField(say("Mac 암호"), text: $password)
                    .textContentType(.password)
                    .focused($isTyping)
                    .submitLabel(.go)
                    .onSubmit(enter)
                    .modifier(GateField())
            }
            .padding(.top, 6)
            GateButton(say("연결"), act: enter).disabled(!isReady).opacity(password.isEmpty ? 0.4 : 1).padding(.top, -6)
        }
        .task(id: why) {
            user = sight.user
            password = ""
            try? await Task.sleep(for: .seconds(0.35))
            isTyping = true
        }
    }

    private func enter() {
        guard isReady else { return }
        isTyping = false
        sight.enter(Far.Login(user: user.trimmingCharacters(in: .whitespaces), password: password))
        password = ""
    }
}

private struct GateBox<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) { content }
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: 340, alignment: .leading)
            .padding(.horizontal, 24)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

private struct GateButton: View {
    private let words: String
    private let isMain: Bool
    private let act: () -> Void

    init(_ words: String, isMain: Bool = true, act: @escaping () -> Void) { (self.words, self.isMain, self.act) = (words, isMain, act) }

    var body: some View {
        FarTap(words, isOn: isMain, act: act) {
            Text(words).type(.plain, .semibold)
                .frame(maxWidth: .infinity, minHeight: 46)
                .background(isMain ? Tone.strong : Tone.fill, in: .rect(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.plain)
        .padding(.top, 6)
    }
}

private struct GateField: ViewModifier {
    func body(content: Content) -> some View {
        content.type(.plain).foregroundStyle(Tone.strong)
            .padding(.horizontal, 14)
            .frame(minHeight: 46)
            .background(Tone.fill, in: .rect(cornerRadius: 12, style: .continuous))
    }
}
#endif
