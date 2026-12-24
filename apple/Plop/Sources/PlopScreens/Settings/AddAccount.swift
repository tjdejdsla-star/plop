import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 어떤 계정을 넣을지 고르고, 그 계정을 더하는 쪽.
struct AddAccountPage: View {
    let kind: String?
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        if kind == "google" { AddGoogle() } else if let ai = AI(engine: kind) { AddAccount(ai: ai) } else { kinds }
    }

    private var kinds: some View {
        AccountPaper(say("계정 추가"), lead: say("어떤 계정을 넣을까요?")) {
            PaperGroup(lead: AccountSpot.lead) {
                line(AI.claude.dot.name, say("대화·코딩"), at: "claude") { EngineDot(.claude, side: 10, isFlat: true) }
                line(AI.codex.dot.name, say("코딩"), at: "codex") { EngineDot(.codex, side: 10, isFlat: true) }
                line(AI.gemini.dot.name, say("로그인 또는 API 키"), at: "gemini") { EngineDot(.gemini, side: 10, isFlat: true) }
                if plop.settings.accounts.value?.google != nil { line(say("Google"), say("메일 보내기·Drive"), at: "google") { GoogleDot() } }
            }
        }
        .task { await plop.settings.accounts.watch() }
    }

    private func line(_ name: String, _ about: String, at kind: String, @ViewBuilder dot: () -> some View) -> some View {
        let mark = dot()
        return RowButton { go(.settings(.ai, at: "/add/\(kind)")) } label: {
            HStack(spacing: Space.medium) {
                mark.frame(width: AccountSpot.slot).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).type(.value, .semibold).foregroundStyle(Tone.strong)
                    Text(about).type(.sub).foregroundStyle(Tone.faint)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Glyph(.next, 13, .semibold).foregroundStyle(Tone.trace)
            }
            .padding(.horizontal, Space.row)
            .padding(.vertical, 6)
            .frame(minHeight: 60)
        }
        .rowLine(from: AccountSpot.lead, height: 0.5)
    }
}

/// AI 계정 하나를 더한다. 로그인은 그 AI 의 창이 컴퓨터에서 열린다.
private struct AddAccount: View {
    let ai: AI
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var name = ""
    @State private var key = ""
    @State private var usesKey = false
    @State private var isSending = false
    @State private var fault: String?

    var body: some View {
        AccountPaper(say("\(ai.dot.name) 계정 추가")) {
            if ai == .gemini {
                Picker(say("등록 방식"), selection: $usesKey) {
                    Text(say("로그인")).tag(false)
                    Text(say("API 키")).tag(true)
                }
                .pickerStyle(.segmented).disabled(isSending).paperSide()
            }
            if usesKey { keyed } else {
                PaperGroup(say("별칭")) { AccountSlot(hint: say("예: 업무용"), text: $name) {} }
                Text(fault ?? say("Mac 에서 로그인 창이 열려요.")).type(.sub).foregroundStyle(Tone.faint)
                    .fixedSize(horizontal: false, vertical: true).paperSide().padding(.top, 10)
            }
            AccountButton(title, isOff: isOff, isFlat: usesKey, action: send).paperSide().padding(.top, 16)
        }
        .disabled(isSending)
        .onChange(of: name) { if name.count > 20 { name = String(name.prefix(20)) } }
        .onChange(of: usesKey) { (key, fault) = ("", nil) }
        .onChange(of: key) { if !key.isEmpty { fault = nil } }
        .onDisappear { key = "" }
    }

    private var title: String {
        if isSending { return usesKey ? say("등록 중…") : say("잇는 중…") }
        return usesKey ? say("키로 등록") : say("추가하고 로그인")
    }

    @ViewBuilder private var keyed: some View {
        PaperHead(say("Google AI Studio API 키"))
        AccountSlot(hint: say("API 키 붙여 넣기"), text: $key, isSecret: true, isBoxed: true) {}.paperSide()
        if let line = problem ?? fault { Text(line).type(.sub, .medium).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true).paperSide().padding(.top, 8) }
        PaperHead(say("별칭 (선택)"))
        AccountSlot(hint: say("예: 업무용"), text: $name, isBoxed: true) {}.paperSide()
        VStack(alignment: .leading, spacing: 10) {
            Text(say("연결된 Mac에 키를 보관하고, AI 자동 선택에 이 계정을 추가해요."))
            Text(say("Google AI 구독과 API 요금은 별도예요. 무료 사용에는 한도가 있고 유료 프로젝트는 사용량에 따라 요금이 나가요."))
            HStack(spacing: 20) {
                link(say("키 발급"), "https://aistudio.google.com/apikey")
                link(say("공식 요금표"), "https://ai.google.dev/gemini-api/docs/pricing")
            }
        }
        .type(.sub).foregroundStyle(Tone.muted).paperSide().padding(.top, 12)
    }

    @ViewBuilder private func link(_ title: String, _ address: String) -> some View {
        if let address = URL(string: address) {
            Link(destination: address) { Text(title).underline().frame(minHeight: 40) }.buttonStyle(.plain).foregroundStyle(Tone.strong)
        }
    }

    private var bare: String { key.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var isOff: Bool { isSending || usesKey && (bare.isEmpty || problem != nil) }

    private var problem: String? {
        if bare.contains(where: \.isWhitespace) { return say("키 중간에 공백이 있어요. 키만 다시 붙여 넣어 주세요.") }
        return bare.count > 4096 ? say("키가 너무 길어요. 키만 붙여 넣어 주세요.") : nil
    }

    /// 열쇠는 보내는 순간 칸에서 지운다. 안 되면 그 자리에서 까닭을 말한다.
    private func send() {
        guard !isOff else { return }
        let sent = usesKey ? bare : nil
        (key, fault, isSending) = ("", nil, true)
        Task {
            fault = await plop.add(account: name, of: ai, key: sent)
            isSending = false
            guard let fault else { return go(.settings(.ai)) }
            if sent != nil { AccessibilityNotification.Announcement(fault).post() }
        }
    }
}

/// 계정을 더하는 쪽 맨 아래의 넓은 단추.
struct AccountButton: View {
    private let title: String
    private let isOff: Bool
    private let isFlat: Bool
    private let action: () -> Void

    init(_ title: String, isOff: Bool, isFlat: Bool = false, action: @escaping () -> Void) {
        (self.title, self.isOff, self.isFlat, self.action) = (title, isOff, isFlat, action)
    }

    var body: some View {
        let isDull = isOff && isFlat
        Button(action: action) {
            Text(title)
                .type(.value, .semibold)
                .foregroundStyle(isDull ? Tone.muted : Tone.inverse)
                .frame(maxWidth: .infinity, minHeight: 50)
                .background(isDull ? Tone.strong.opacity(0.09) : Tone.strong, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
        .disabled(isOff)
        .opacity(isOff && !isFlat ? 0.4 : 1)
    }
}

/// 이름이나 키를 적는 칸. 키와 함께 놓일 때만 테두리가 있다.
struct AccountSlot: View {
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
            #if os(iOS)
            .textInputAutocapitalization(isSecret ? .never : nil)
            #endif
            .focused($isTyping)
            .onAppear { if isMac, isSecret { isTyping = true } }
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
