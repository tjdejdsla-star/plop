import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// AI 하나: 쓰기, 계정, 모델, 안 될 때 살펴보기.
struct EnginePage: View {
    let id: String
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(family?.engine.name ?? say("AI")) {
            SettingLoaded(plop.settings.engines) { engines in
                if let family = family(in: engines) {
                    state(family)
                    if family.engine.ai != .local { AccountGroup(ai: family.engine.ai) }
                    if !family.engine.models.isEmpty { ModelGroup(engine: family.engine) }
                    if family.engine.link != .missing { Checkup(engine: family.engine) }
                } else {
                    Blank(say("이 AI 는 목록에 없어요"), .spark)
                }
            }
        }
        .task { await plop.settings.accounts.watch() }
    }

    private var family: Family? { plop.settings.engines.value.flatMap(family) }
    private func family(in engines: Engines) -> Family? { Family.all(engines, plop.settings.accounts.value ?? []).first { $0.id == id } }

    private func state(_ family: Family) -> some View {
        SettingGroup {
            if family.engine.link == .ready {
                SwitchRow(say("쓰기"), Binding { family.isOn } set: { plop.set(engines: family.ids, on: $0) }, sub: family.line)
            } else {
                LongRow(family.line ?? say("지금은 쓸 수 없어요"), family.engine.line) {
                    if family.engine.isBusy {
                        PlopDesign.Mark.running
                    } else if let fix = family.engine.fix, let label = family.engine.fixLabel {
                        GlassButton(label, nil, .main, size: .small) { plop.connect(engine: family.engine.id, fix) }
                    }
                }
            }
        }
    }
}

// MARK: - 계정

private struct AccountGroup: View {
    let ai: AI
    @Environment(Plop.self) private var plop
    @State private var isAdding = false
    @State private var isAsking = false

    var body: some View {
        let rows = (plop.settings.accounts.value ?? []).filter { $0.ai == ai }
        SettingGroup(say("계정"), hint: rows.count > 1 ? say("앞 계정의 사용량을 다 쓰면 다음 계정이 이어서 해요.") : nil) {
            ForEach(Array(rows.enumerated()), id: \.element.id) { at, account in
                AccountRow(account: account, isOnly: rows.count == 1, orders: orders(rows.map(\.id), at))
            }
            if isAdding { AddAccount(ai: ai) { isAdding = false } }
            if plop.settings.accounts.value == nil { SkeletonRows(1) }
        } tail: {
            GlassButton(.retry, say("로그인했는지 다시 보기"), size: .small) {
                isAsking = true
                Task {
                    await plop.refreshAccounts()
                    isAsking = false
                }
            }
            .disabled(isAsking)
            GlassButton(isAdding ? .close : .plus, isAdding ? say("그만두기") : say("계정 더하기"), size: .small) { isAdding.toggle() }
        }
        .here("accounts")
    }

    /// 이어받는 차례를 바꾸는 길. 본체는 Claude 의 차례만 받는다.
    private func orders(_ ids: [String], _ at: Int) -> [MenuItem] {
        guard ai == .claude, ids.count > 1 else { return [] }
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
    let isOnly: Bool
    let orders: [MenuItem]
    @Environment(Plop.self) private var plop
    @State private var isOpen = false

    var body: some View {
        Row(account.name, sub: line, action: { isOpen = true }) {} tail: {
            if account.isChosen, !isOnly { Text(say("사용 중")).type(.sub).foregroundStyle(Tone.faint) }
            Glyph(.dots, 14, .medium).foregroundStyle(Tone.muted).popup($isOpen) { MenuList(acts, orders, last) }
        }
    }

    private var line: String {
        switch account.state {
        case .ready: account.isKey ? say("API 키로 써요") : account.standsBy ? say("다음 차례에 이어받아요") : say("로그인했어요")
        case .signedOut: say("로그인이 필요해요")
        case .unknown: account.isKey ? say("키 보관소에 키가 없어요") : say("연결을 확인하지 못했어요")
        }
    }

    private var acts: [MenuItem] {
        var items: [MenuItem] = []
        if !account.isChosen, account.state == .ready { items.append(MenuItem(say("이 계정으로 쓰기"), .check) { press(.select) }) }
        if !account.isKey { items.append(MenuItem(account.state == .ready ? say("다시 로그인") : say("로그인"), .key) { press(.login) }) }
        return items
    }

    /// 로그인 자료는 컴퓨터에 남아 다시 더할 수 있지만, 같은 이름으로 되살리는 길은 없어 한 번 더 묻는다.
    private var last: [MenuItem] {
        account.isFirst ? [] : [MenuItem(say("목록에서 빼기"), .trash, again: say("이 계정을 뺄까요?")) { press(.remove) }]
    }

    private func press(_ act: API.AccountAct) { Task { await plop.press(account: account, act) } }
}

/// 계정 하나를 더한다. 로그인은 그 AI 의 창이 컴퓨터에서 열린다.
private struct AddAccount: View {
    let ai: AI
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var name = ""
    @State private var key = ""
    @State private var usesKey = false
    @State private var isSending = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            if takesKey {
                Chooser($usesKey, [Choice(false, say("로그인")), Choice(true, say("API 키"))], wide: true)
            }
            Field($name, say("이름(예: 회사 계정)"), done: send)
            if usesKey { Field($key, say("Google AI Studio 의 API 키"), secret: true, done: send) }
            HStack {
                Hint(usesKey ? say("키는 이 컴퓨터의 키 보관소에만 있어요.") : say("컴퓨터에서 로그인 창이 열려요."))
                GlassButton(say("더하기"), nil, .main, size: .small, action: send).disabled(isSending || usesKey && key.isEmpty)
            }
        }
        .padding(.horizontal, Space.card)
        .padding(.vertical, Space.medium)
    }

    /// 본체는 Gemini 의 열쇠만, 그것도 이 컴퓨터 앞에서만 받는다.
    private var takesKey: Bool { ai == .gemini && Taste.isMac }

    private func send() {
        guard !isSending else { return }
        isSending = true
        Task {
            if await plop.add(account: name, of: ai, key: usesKey ? key.trimmingCharacters(in: .whitespacesAndNewlines) : nil) { done() }
            isSending = false
        }
    }
}

// MARK: - 모델과 살펴보기

private struct ModelGroup: View {
    let engine: PlopData.Engine
    @Environment(Plop.self) private var plop

    var body: some View {
        let isPro = plop.settings.depth == .pro
        SettingGroup(say("모델"), hint: isPro ? say("새로 나온 모델은 이름을 적어 더할 수 있어요.") : nil) {
            ForEach(engine.models) { model in
                LongRow(model.name, [model.title == model.name ? nil : model.title, model.note].compactMap(\.self).joined(separator: " · ")) {
                    // 이름만 있는 것이 손수 더한 것이다
                    if isPro, model.title == nil {
                        GlassButton(.close, say("\(model.name) 빼기"), size: .small) { plop.set(model: model.id, of: engine.id, on: false) }
                    }
                }
            }
            if isPro { AddLine(say("모델 이름")) { plop.set(model: $0, of: engine.id, on: true) } }
        }
        .here("models")
    }
}

private struct Checkup: View {
    let engine: PlopData.Engine
    @Environment(Plop.self) private var plop
    @State private var found: String?
    @State private var isLooking = false

    var body: some View {
        SettingGroup(say("안 될 때")) {
            Row(say("무엇이 문제인지 살펴보기")) {} tail: {
                if isLooking {
                    PlopDesign.Mark.running
                } else {
                    GlassButton(say("살펴보기"), size: .small, action: look)
                }
            }
            if let found {
                Text(found).type(.sub).foregroundStyle(Tone.muted).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Space.card).padding(.vertical, Space.medium)
            }
        }
        .here("checkup")
    }

    private func look() {
        isLooking = true
        Task {
            found = await plop.checkup(engine: engine.id)
            isLooking = false
        }
    }
}
