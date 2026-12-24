import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 어떤 계정을 넣을지 고르고, 그 계정을 더하는 쪽.
struct AddAccountPage: View {
    let ai: AI?
    @Environment(\.go) private var go

    var body: some View {
        if let ai { AddAccount(ai: ai) } else { kinds }
    }

    private var kinds: some View {
        SettingPage(say("계정 추가"), lead: say("어떤 계정을 넣을까요?")) {
            SettingGroup {
                kind(.claude, say("대화·코딩"))
                kind(.codex, say("코딩"))
                kind(.gemini, say("로그인 또는 API 키"))
            }
            if !Taste.isMac { SettingHint(say("Google 계정은 Mac 에서 더할 수 있어요")) }
        }
    }

    private func kind(_ ai: AI, _ about: String) -> some View {
        RowButton { go(.settings(.ai, at: "/add/\(ai.dot.rawValue)")) } label: {
            HStack(spacing: Space.medium) {
                EngineDot(ai.dot, side: 10).frame(width: AccountLines.dot).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(ai.dot.name).type(.value, .semibold).foregroundStyle(Tone.strong)
                    Text(about).type(.sub).foregroundStyle(Tone.faint)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Glyph(.next, pick(10, 13), .semibold).foregroundStyle(Tone.trace)
            }
            .padding(.horizontal, Space.row)
            .frame(minHeight: 60)
        }
        .rowLine(from: Space.row + AccountLines.dot + Space.medium, height: pick(1, 0.5))
    }
}

/// 계정 하나를 더한다. 로그인은 그 AI 의 창이 컴퓨터에서 열린다.
private struct AddAccount: View {
    let ai: AI
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var name = ""
    @State private var key = ""
    @State private var usesKey = false
    @State private var isSending = false

    var body: some View {
        SettingPage(say("\(ai.dot.name) 계정 추가")) {
            if takesKey {
                Chooser($usesKey, [Choice(false, say("로그인")), Choice(true, say("API 키"))], .track, wide: true)
                    .disabled(isSending).padding(.top, SettingGap.plain)
            }
            if usesKey { keyed } else {
                SettingGroup(say("별칭"), hint: say("Mac 에서 로그인 창이 열려요.")) { AccountSlot(hint: say("예: 업무용"), text: $name, done: send) }
            }
            button.padding(.top, 16)
        }
        .onChange(of: name) { if name.count > 20 { name = String(name.prefix(20)) } }
        .onChange(of: usesKey) { key = "" }
    }

    /// 본체는 Gemini 의 열쇠만, 그것도 이 컴퓨터 앞에서만 받는다.
    private var takesKey: Bool { ai == .gemini && Taste.isMac }

    @ViewBuilder private var keyed: some View {
        SettingHead(say("Google AI Studio API 키"))
        AccountSlot(hint: say("API 키 붙여 넣기"), text: $key, isSecret: true, isBoxed: true, done: send)
        if let problem { Text(problem).type(.sub, .medium).foregroundStyle(Tone.strong).padding(.top, 8) }
        SettingHead(say("별칭 (선택)"))
        AccountSlot(hint: say("예: 업무용"), text: $name, isBoxed: true, done: send)
        VStack(alignment: .leading, spacing: 10) {
            Text(say("연결된 Mac에 키를 보관하고, AI 자동 선택에 이 계정을 추가해요."))
            Text(say("Google AI 구독과 API 요금은 별도예요. 무료 사용에는 한도가 있고 유료 프로젝트는 사용량에 따라 요금이 나가요."))
            HStack(spacing: 20) {
                link(say("키 발급"), "https://aistudio.google.com/apikey")
                link(say("공식 요금표"), "https://ai.google.dev/gemini-api/docs/pricing")
            }
        }
        .type(.sub).foregroundStyle(Tone.muted).padding(.top, 12)
    }

    @ViewBuilder private func link(_ title: String, _ address: String) -> some View {
        if let address = URL(string: address) {
            Link(destination: address) { Text(title).underline().frame(minHeight: 40) }.buttonStyle(.plain).foregroundStyle(Tone.strong)
        }
    }

    private var button: some View {
        let isDull = isOff && usesKey
        return Button(action: send) {
            Text(isSending ? usesKey ? say("등록 중…") : say("잇는 중…") : usesKey ? say("키로 등록") : say("추가하고 로그인"))
                .type(.value, .semibold)
                .foregroundStyle(isDull ? Tone.muted : Tone.inverse)
                .frame(maxWidth: .infinity, minHeight: 50)
                .background(isDull ? Tone.strong.opacity(0.09) : Tone.strong, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .disabled(isOff)
        .opacity(isOff && !usesKey ? 0.4 : 1)
    }

    private var bare: String { key.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isOff: Bool { isSending || usesKey && (bare.isEmpty || problem != nil) }

    private var problem: String? {
        if bare.contains(where: \.isWhitespace) { return say("키 중간에 공백이 있어요. 키만 다시 붙여 넣어 주세요.") }
        return bare.count > 4096 ? say("키가 너무 길어요. 키만 붙여 넣어 주세요.") : nil
    }

    private func send() {
        guard !isOff else { return }
        isSending = true
        Task {
            if await plop.add(account: name, of: ai, key: usesKey ? bare : nil) { go(.settings(.ai)) }
            isSending = false
        }
    }
}

/// 이름이나 키를 적는 칸. 키와 함께 놓일 때만 테두리가 있다.
private struct AccountSlot: View {
    let hint: String
    @Binding var text: String
    var isSecret = false
    var isBoxed = false
    let done: () -> Void
    @FocusState private var isTyping: Bool

    var body: some View {
        Group { if isSecret { SecureField(hint, text: $text) } else { TextField(hint, text: $text) } }
            .textFieldStyle(.plain)
            .autocorrectionDisabled()
            .focused($isTyping)
            .onSubmit(done)
            .type(.value)
            .foregroundStyle(Tone.strong)
            .padding(.horizontal, isBoxed ? 18 : Space.row)
            .frame(minHeight: 50)
            .overlay {
                if isBoxed {
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .strokeBorder(Tone.strong.opacity(isTyping ? 1 : 0.22), lineWidth: isTyping ? 1.5 : 1).allowsHitTesting(false)
                }
            }
    }
}
