#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 이 Mac 의 계정들. AI 계정 아래에, 이 Mac 에서 직접 로그인해 메일을 보내고 드라이브에 올리는 Google 계정이 온다.
struct AccountsOnMac: View {
    let accounts: [Account]
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @Environment(\.go) private var go
    @State private var isPicking = false
    @State private var problem: String?
    @State private var isBusy = false

    var body: some View {
        SettingGroup(say("계정"), hint: problem ?? say("AI 계정은 한도를 다 쓰면 다음 계정으로 넘겨요.")) {
            AccountLines(accounts: accounts)
            if let book = plop.gear.google.value { lines(book) }
            RowButton { go(.settings(.ai, at: "/add")) } label: {
                HStack(spacing: Space.medium) {
                    Glyph(.plus, 12, .semibold).foregroundStyle(Tone.muted).frame(width: AccountLines.dot)
                    Text(say("계정 더하기")).type(.sub).foregroundStyle(Tone.text)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, Space.row)
                .frame(minHeight: 41)
            }
        } tail: {
            WordButton(say("새로 고침"), step: .sub) { Task { await plop.refreshAccounts() } }
        }
        .here("accounts")
        .task { await plop.gear.google.watch() }
        .onAppear { plop.gear.google.expire() }
        .fileImporter(isPresented: $isPicking, allowedContentTypes: [.json]) { result in
            if case .success(let file) = result { register(file) }
        }
    }

    @ViewBuilder private func lines(_ book: GoogleBook) -> some View {
        ForEach(book.accounts) { account in
            LongRow(account.mail, line(account)) {
                RowMenu(say("\(account.mail) 더 보기")) { menu(account) }
            }
        }
        if book.isWaiting {
            LongRow(say("브라우저에서 로그인을 마쳐 주세요"), nil) {
                HStack(spacing: Space.small) {
                    PlopDesign.Mark.running
                    GlassButton(say("그만두기"), size: .small) { run(.cancel) }
                }
            }
            // 로그인을 마친 것은 브라우저만 안다. 보고 있는 동안만 묻는다
            .task {
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(2))
                    await plop.gear.google.reload()
                }
            }
        } else if book.isReady {
            LongRow(book.accounts.isEmpty ? say("연결된 Google 계정이 없어요") : say("다른 Google 계정"), book.line ?? say("메일을 보내거나 드라이브에 올릴 때 써요. 나가기 직전에는 늘 물어봐요.")) {
                GlassButton(say("로그인"), size: .small) { run(.join(["mail", "drive"])) }.disabled(isBusy)
            }
        } else {
            LongRow(say("연결된 Google 계정이 없어요"), book.line ?? say("Google Cloud 에서 받은 데스크톱 앱의 파일(JSON)을 한 번 골라 주세요")) {
                GlassButton(say("파일 고르기"), size: .small) { isPicking = true }
            }
        }
    }

    private func line(_ account: GoogleBook.Account) -> String {
        if account.isStale { return say("로그인이 풀렸어요. 다시 로그인해 주세요.") }
        let names = account.services.map { $0 == "mail" ? say("메일 보내기") : $0 == "drive" ? say("드라이브에 올리기") : $0 }
        return ((account.isFirst ? [say("먼저 쓰는 계정")] : []) + names).joined(separator: " · ")
    }

    private func menu(_ account: GoogleBook.Account) -> [[MenuItem]] {
        [
            account.isFirst ? [] : [MenuItem(say("먼저 쓰기"), .check) { run(.first(account.id)) }],
            [MenuItem(say("끊기"), .close, again: say("다시 쓰려면 로그인해야 해요")) { run(.leave(account.id)) }],
        ].filter { !$0.isEmpty }
    }

    private func run(_ act: API.GoogleAct) {
        isBusy = true
        Task {
            if let url = await plop.google(act) { open(url) }
            isBusy = false
        }
    }

    private func register(_ file: URL) {
        let isOpen = file.startAccessingSecurityScopedResource()
        defer { if isOpen { file.stopAccessingSecurityScopedResource() } }
        guard let data = try? Data(contentsOf: file), let json = JSON(reading: data) else { return problem = say("이 파일을 읽지 못했어요") }
        problem = nil
        run(.register(json))
    }
}
#endif
