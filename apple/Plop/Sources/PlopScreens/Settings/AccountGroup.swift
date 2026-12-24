import PlopData
import PlopDesign
import PlopStore
import SwiftUI

struct AccountGroup: View {
    let accounts: [Account]

    var body: some View {
        SettingGroup(say("AI"), hint: say("AI 계정은 한도를 다 쓰면 다음 계정으로 넘겨요."), icons: true) { AccountLines(accounts: accounts) }.here("accounts")
    }
}

/// 이어 둔 AI 계정들. 같은 AI 끼리 모으고, 처음부터 있던 것을 앞에.
struct AccountLines: View {
    let accounts: [Account]
    /// 점이 앉는 너비. 글은 그 뒤에서 시작한다.
    static let dot: CGFloat = 24
    @Environment(Plop.self) private var plop

    var body: some View {
        let order: [AI] = [.claude, .codex, .gemini]
        let rows = order.flatMap { ai in accounts.filter { $0.ai == ai } }
        ForEach(rows) { account in
            AccountRow(account: account, orders: orders(account, rows.filter { $0.ai == account.ai }.map(\.id)))
                .rowLine(from: Taste.isMac && account.id == rows.last?.id ? 0 : Space.row + Self.dot + Space.medium)
        }
    }

    /// 이어받는 차례를 바꾸는 길. 본체는 Claude 의 차례만 받는다.
    private func orders(_ account: Account, _ ids: [String]) -> [MenuItem] {
        guard account.ai == .claude, ids.count > 1, let at = ids.firstIndex(of: account.id) else { return [] }
        let swap = { (to: Int) in
            var new = ids
            new.swapAt(at, to)
            plop.order(accounts: new)
        }
        return (at > 0 ? [MenuItem(say("앞으로 당기기"), .send) { swap(at - 1) }] : [])
            + (at < ids.count - 1 ? [MenuItem(say("뒤로 미루기"), .bottom) { swap(at + 1) }] : [])
    }
}

private struct AccountRow: View {
    let account: Account
    let orders: [MenuItem]
    @State private var isAsking = false
    @Environment(Plop.self) private var plop

    var body: some View {
        HStack(spacing: Space.medium) {
            EngineDot(account.ai.dot, side: 10).frame(width: AccountLines.dot).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 0) {
                    Text(account.ai.dot.name).type(.value, .semibold).foregroundStyle(Tone.strong)
                    if let other { Text(" · \(other)").type(.value).foregroundStyle(Tone.faint) }
                }
                .lineLimit(1)
                Text(line).type(.sub).foregroundStyle(Tone.faint).lineLimit(2)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if account.state == .signedOut, !account.isKey { GlassButton(say("로그인"), size: .small) { press(.login) } }
            #if os(macOS)
            if account.state == .ready, !account.isChosen { WordButton(say("이 계정으로 전환"), step: .sub) { press(.select) } }
            if !account.isFirst {
                WordButton(say("목록에서 빼기"), step: .sub) { isAsking = true }.confirm($isAsking, dropping, yes: say("목록에서 빼기")) { press(.remove) }
            }
            #else
            // 처음부터 있던 계정에는 여기서 할 것이 거의 없다. 줄을 길게 누르면 나온다
            if !account.isFirst || !account.isChosen && account.state == .ready { RowMenu(say("\(name) 더 보기")) { menu } }
            #endif
        }
        .padding(.horizontal, Space.row)
        .frame(minHeight: pick(56, 60))
        .contentShape(Rectangle())
        .heldMenu { menu }
        .accessibilityElement(children: .contain)
    }

    /// AI 의 이름과 다를 때만 붙이는, 내가 지은 이름.
    private var other: String? { account.name.caseInsensitiveCompare(account.ai.dot.name) == .orderedSame ? nil : account.name }
    private var name: String { [account.ai.dot.name, other].compactMap(\.self).joined(separator: " · ") }

    private var line: String {
        switch account.state {
        case .ready where account.isKey: account.isChosen ? say("API 키 저장됨 · 사용 중") : say("API 키 저장됨")
        case .ready: account.isChosen ? say("사용 중") : account.standsBy ? say("한도가 차면 여기로 넘어가요") : say("연결됨")
        case .signedOut: say("로그인이 풀렸어요")
        case .unknown: account.isKey ? say("키 보관소 확인 필요") : say("연결 확인 필요")
        }
    }

    private var menu: [[MenuItem]] {
        [
            !account.isChosen && account.state == .ready ? [MenuItem(say("이 계정으로 전환"), .check) { press(.select) }] : [],
            (account.isKey ? [] : [MenuItem(account.state == .signedOut ? say("로그인") : say("다시 로그인"), .key) { press(.login) }]) + orders,
            // 로그인 자료는 컴퓨터에 남아 다시 더할 수 있지만, 같은 이름으로 되살리는 길은 없어 한 번 더 묻는다
            account.isFirst
                ? []
                : [MenuItem(say("목록에서 빼기"), .trash, again: dropping) { press(.remove) }],
        ].filter { !$0.isEmpty }
    }

    private var dropping: String {
        account.isKey ? say("목록에서만 빼요. 키는 키 보관소에 남아요.") : say("목록에서만 빼요. Mac의 로그인 자료는 남아요.")
    }

    private func press(_ act: API.AccountAct) { Task { await plop.press(account: account, act) } }
}

/// 어떤 계정을 넣을지 고르고, 그 계정을 더하는 쪽.
struct AddAccountPage: View {
    let ai: AI?
    @Environment(\.go) private var go

    var body: some View {
        if let ai { AddAccount(ai: ai) } else { kinds }
    }

    private var kinds: some View {
        SettingPage(say("계정 추가"), lead: say("어떤 계정을 넣을까요?")) {
            SettingGroup(icons: true) {
                kind(.claude, say("대화·코딩"))
                kind(.codex, say("코딩"))
                kind(.gemini, say("로그인 또는 API 키"))
            }
            if !Taste.isMac { SettingHint(say("Google 계정은 Mac 에서 더할 수 있어요")) }
        }
    }

    private func kind(_ ai: AI, _ about: String) -> some View {
        Row(ai.dot.name, sub: about, opens: true, action: { go(.settings(.ai, at: "/add/\(ai.dot.rawValue)")) }) {
            EngineDot(ai.dot, side: 10).frame(width: PlopDesign.Mark.slot).accessibilityHidden(true)
        } tail: { EmptyView() }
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
            VStack(alignment: .leading, spacing: 14) {
                if takesKey { Chooser($usesKey, [Choice(false, say("로그인")), Choice(true, say("API 키"))], .track, wide: true) }
                VStack(alignment: .leading, spacing: 8) {
                    Text(say("별칭")).type(.sub, .medium).foregroundStyle(Tone.faint)
                    Field($name, say("예: 업무용"), done: send)
                }
                if usesKey { Field($key, say("Google AI Studio 의 API 키"), secret: true, done: send) }
                Text(usesKey ? say("키는 이 컴퓨터의 키 보관소에만 있어요.") : say("Mac 에서 로그인 창이 열려요.")).type(.sub).foregroundStyle(Tone.faint)
                GlassButton(isSending ? say("더하는 중") : usesKey ? say("키로 등록") : say("추가하고 로그인"), nil, .main, size: .big, wide: true, action: send)
                    .disabled(isSending || usesKey && key.isEmpty)
            }
            .padding(.top, 22)
        }
    }

    /// 본체는 Gemini 의 열쇠만, 그것도 이 컴퓨터 앞에서만 받는다.
    private var takesKey: Bool { ai == .gemini && Taste.isMac }

    private func send() {
        guard !isSending else { return }
        isSending = true
        Task {
            if await plop.add(account: name, of: ai, key: usesKey ? key.trimmingCharacters(in: .whitespacesAndNewlines) : nil) { go(.settings(.ai)) }
            isSending = false
        }
    }
}
