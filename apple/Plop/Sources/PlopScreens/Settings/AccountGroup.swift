import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 플롭이 일할 때 쓰는 계정들. AI 계정 아래에, 메일과 Drive 에 쓰는 Google 계정이 온다.
struct AccountGroup: View {
    let book: AccountBook
    @Environment(Plop.self) private var plop
    @State private var message = ""
    @State private var isBusy = false
    @State private var isLooking = false
    @State private var dropping: Account?
    @State private var leaving: GoogleBook.Account?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            #if os(macOS)
            SettingGroup(say("계정")) {
                ai
                google
                AddAccountRow()
            } tail: {
                WordButton(isLooking ? say("확인 중") : say("새로 고침"), step: .sub, tone: Tone.faint, action: look).disabled(isLooking || isBusy)
            }
            if isBusy || !message.isEmpty || book.google?.fault != nil { notice.padding(.horizontal, 2).padding(.top, 8) }
            #else
            if !message.isEmpty { notice.padding(.top, 8) }
            SettingGroup(say("AI")) { ai }
            if let all = book.google { SettingGroup(say("Google"), hint: all.isHere ? nil : say("Google 계정은 Mac 에서 바꿔요.")) { google } }
            if message.isEmpty { notice.padding(.top, 8) }
            #endif
        }
        .here("accounts")
        .disabled(isBusy)
        .alert(say("목록에서 빼기"), isPresented: Binding(there: $dropping), presenting: dropping) { account in
            Button(say("취소"), role: .cancel) {}
            Button(say("목록에서 빼기"), role: .destructive) { press(account, .remove) }
        } message: { account in
            Text(account.isKey ? say("목록에서만 빼요. 키는 키 보관소에 남아요.") : say("목록에서만 빼요. Mac의 로그인 자료는 남아요."))
        }
        .alert(say("연결 해제"), isPresented: Binding(there: $leaving), presenting: leaving) { account in
            Button(say("취소"), role: .cancel) {}
            Button(say("해제"), role: .destructive) { change(.leave(account.id), done: say("연결을 해제했어요.")) }
        } message: { account in
            Text(say("\(account.mail ?? account.label ?? say("이 계정")) 연결을 이 Mac에서 지우고 Google 에서 플롭 권한을 해제할까요?"))
        }
    }

    private var ai: some View {
        let order: [AI] = [.claude, .codex, .gemini]
        let rows = order.flatMap { ai in book.ai.filter { $0.ai == ai }.sorted { $0.isFirst && !$1.isFirst } }
        return ForEach(rows) { account in
            AccountRow(account: account, orders: orders(account, rows.filter { $0.ai == account.ai }.map(\.id)), press: { press(account, $0) }, drop: { dropping = account })
                .rowLine(from: line(isLast: account.id == rows.last?.id), height: pick(account.id == rows.last?.id ? 1 : 0.5, 0.5))
        }
    }

    @ViewBuilder private var google: some View {
        if let all = book.google {
            if all.accounts.isEmpty { GoogleNone().rowLine(from: 0) }
            ForEach(Array(all.accounts.enumerated()), id: \.element.id) { at, account in
                GoogleRow(account: account, place: at + 1, isOnly: all.accounts.count == 1, isHere: all.isHere, change: change) { leaving = account }
                    .rowLine(from: line(isLast: at == all.accounts.count - 1), height: pick(at == all.accounts.count - 1 ? 1 : 0.5, 0.5))
            }
        }
    }

    /// 선은 표시 뒤의 글에서 시작한다. Mac 의 종류와 종류 사이만 끝까지 간다.
    private func line(isLast: Bool) -> CGFloat { Taste.isMac && isLast ? 0 : AccountSpot.lead }

    private var notice: some View {
        let hint = (book.google?.accounts.count ?? 0) > 1 ? say("일을 맡길 때 \"학교 메일로\"처럼 말하면 그 Google 계정을 써요.") : say("AI 계정은 한도를 다 쓰면 다음 계정으로 넘겨요.")
        return Text(isBusy ? say("변경 중이에요…") : !message.isEmpty ? message : book.google?.fault ?? hint)
            .type(.sub).foregroundStyle(message.isEmpty ? Tone.faint : Tone.strong).fixedSize(horizontal: false, vertical: true)
    }

    private func look() {
        (message, isLooking) = ("", true)
        Task {
            await plop.refreshAccounts()
            isLooking = false
        }
    }

    private func press(_ account: Account, _ act: API.AccountAct) {
        isBusy = true
        Task {
            message = await plop.press(account: account, act)
            isBusy = false
        }
    }

    private func change(_ act: API.GoogleAct, done: String) {
        isBusy = true
        Task {
            message = await plop.google(act) ?? done
            isBusy = false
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

extension Binding where Value == Bool {
    /// 무엇이 들어 있는 동안 참. 물음 창을 닫으면 비운다.
    init<Thing: Sendable>(there thing: Binding<Thing?>) {
        self.init { thing.wrappedValue != nil } set: { if !$0 { thing.wrappedValue = nil } }
    }
}

/// 계정 줄에서 할 수 있는 것 하나.
struct AccountAct: Identifiable {
    let title: String
    var isDanger = false
    let run: () -> Void
    var id: String { title }
}

/// 점이 앉는 너비와, 그 뒤에서 글이 시작하는 자리.
enum AccountSpot {
    static let slot: CGFloat = 24
    static let lead = Space.row + 36
}

/// 계정 한 줄의 꼴. 아이폰은 꼭 할 일 하나만 단추로 두고 나머지는 더 보기 안에, Mac 은 모두 늘어놓는다.
struct AccountFace<Dot: View>: View {
    let title: String
    var alias: String?
    var tag: String?
    var line: String?
    var first: AccountAct?
    var more: [AccountAct] = []
    @ViewBuilder let dot: Dot

    var body: some View {
        HStack(spacing: Space.medium) {
            dot.frame(width: AccountSpot.slot, height: AccountSpot.slot).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    (Text(title).fontWeight(.semibold) + Text(alias.map { " · \($0)" } ?? "").foregroundStyle(Tone.faint)).type(.value).foregroundStyle(Tone.strong)
                    if let tag {
                        Text(tag).type(11, .medium).foregroundStyle(Tone.muted).padding(.horizontal, 6).padding(.vertical, 2)
                            .background(Tone.strong.opacity(0.07), in: Capsule())
                    }
                }
                if let line { Text(line).type(.sub).foregroundStyle(Tone.faint).lineLimit(2) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            acts
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, 6)
        .frame(minHeight: pick(line == nil ? 44 : 56, 60))
        .contentShape(Rectangle())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(alias.map { "\(title), \($0)" } ?? title)
    }

    @ViewBuilder private var acts: some View {
        HStack(spacing: 8) {
            if let first { GlassButton(first.title, size: .small, action: first.run) }
            #if os(macOS)
            ForEach(more) { act in WordButton(act.title, step: .sub, tone: Tone.faint, action: act.run) }
            #else
            if !more.isEmpty {
                Menu {
                    ForEach(more) { act in Button(act.title, role: act.isDanger ? .destructive : nil, action: act.run) }
                } label: {
                    Glyph(.dots, 15, .semibold).foregroundStyle(Tone.muted).frame(width: 36, height: 44).contentShape(Rectangle())
                }
                .accessibilityLabel(say("\(title) 더 보기"))
            }
            #endif
        }
    }
}

private struct AccountRow: View {
    let account: Account
    let orders: [MenuItem]
    let press: (API.AccountAct) -> Void
    let drop: () -> Void

    var body: some View {
        AccountFace(title: account.ai.dot.name, alias: alias, line: line, first: first, more: more) { EngineDot(account.ai.dot, side: 10, isFlat: true) }
            .heldMenu { held }
    }

    /// AI 의 이름과 다를 때만 붙이는, 내가 지은 이름.
    private var alias: String? { account.name.caseInsensitiveCompare(account.ai.dot.name) == .orderedSame ? nil : account.name }

    private var line: String {
        switch account.state {
        case .ready where account.isKey: account.isChosen ? say("API 키 저장됨 · 사용 중") : say("API 키 저장됨")
        case .ready: account.isChosen ? say("사용 중") : account.standsBy ? say("한도가 차면 여기로 넘어가요") : say("연결됨")
        case .signedOut: say("로그인이 풀렸어요")
        case .unknown: account.isKey ? say("키 보관소 확인 필요") : say("연결 확인 필요")
        }
    }

    private var first: AccountAct? { account.state == .signedOut && !account.isKey ? AccountAct(title: say("로그인")) { press(.login) } : nil }

    private var more: [AccountAct] {
        (account.state == .ready && !account.isChosen ? [AccountAct(title: say("이 계정으로 전환")) { press(.select) }] : [])
            + (account.isFirst ? [] : [AccountAct(title: say("목록에서 빼기"), isDanger: true, run: drop)])
    }

    /// 줄에 없는 것까지. 다시 로그인과 차례 바꾸기는 드물어 길게 눌러야 나온다.
    private var held: [[MenuItem]] {
        [
            (account.isKey ? [] : [MenuItem(account.state == .signedOut ? say("로그인") : say("다시 로그인"), .key) { press(.login) }]) + orders,
            more.map { act in MenuItem(act.title, act.isDanger ? .trash : .check, isDanger: act.isDanger, action: act.run) },
        ].filter { !$0.isEmpty }
    }
}

#if os(macOS)
/// 계정을 더하는 줄.
private struct AddAccountRow: View {
    @Environment(\.go) private var go

    var body: some View {
        RowButton { go(.settings(.ai, at: "/add")) } label: {
            HStack(spacing: Space.medium) {
                Glyph(.plus, 12, .medium).frame(width: AccountSpot.slot)
                Text(say("계정 더하기")).type(.row, .medium)
                Spacer(minLength: 0)
            }
            .foregroundStyle(Tone.muted)
            .padding(.horizontal, Space.row)
            .frame(minHeight: 41)
        }
    }
}
#endif
