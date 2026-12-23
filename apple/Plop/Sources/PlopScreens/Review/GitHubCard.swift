import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// GitHub 와 이어져 있는지와 잇는 단추. 설정의 "도구와 연결"과 PR 화면이 함께 쓴다.
struct GitHubCard: View {
    @Environment(Plop.self) private var plop
    @State private var code: LoginCode?
    @State private var busy = false

    var body: some View {
        let hub = plop.work.gitHub
        Loaded(hub) { now in
            VStack(alignment: .leading, spacing: Space.medium) {
                Rows(icons: true) {
                    Row(say("GitHub"), sub: state(now)) { RowIcon(.link) } tail: { act(now) }
                    if now.state == .ready { ForEach(now.repos) { repo in Row(repo.id, sub: repo.folder) { RowIcon(.folder) } tail: { EmptyView() } } }
                }
                if now.state == .login, let code { LoginSteps(code: code) }
                if now.state == .ready, now.repos.isEmpty { Hint(say("아직 GitHub 저장소에서 한 일이 없어요")) }
            }
        } wait: {
            SkeletonRows(1)
        }
        .task(id: code?.code) { await wait(hub) }
        .onChange(of: hub.value?.state) { if hub.value?.state == .ready { code = nil } }
    }

    private func state(_ hub: GitHub) -> String {
        switch hub.state {
        case .ready: hub.user.map { say("\($0) 계정으로 이어져 있어요") } ?? say("이어져 있어요")
        case .login: say("로그인하면 PR을 만들고 검사와 댓글을 볼 수 있어요")
        case .install: say("컴퓨터에 GitHub 프로그램이 없어요")
        }
    }

    @ViewBuilder private func act(_ hub: GitHub) -> some View {
        switch hub.state {
        case .ready: LeaveGitHub()
        case .login: if code == nil { GlassButton(say("연결하기"), nil, .main, size: .small, action: signIn).disabled(busy) }
        case .install: GlassButton(say("깔기"), nil, .main, size: .small) { if Press.take() { plop.installGitHub() } }
        }
    }

    private func signIn() {
        guard Press.take() else { return }
        busy = true
        Task {
            code = await plop.signInGitHub()
            busy = false
        }
    }

    /// 코드를 넣고 돌아오면 바로 알아차린다. 코드는 15분 동안 쓸 수 있다.
    private func wait(_ hub: Shelf<GitHub>) async {
        guard code != nil else { return }
        for _ in 0..<225 {
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled else { return }
            hub.refresh()
        }
        code = nil
    }
}

/// 끊으면 PR 을 다시 보려고 로그인해야 하므로 한 번 묻는다.
private struct LeaveGitHub: View {
    @Environment(Plop.self) private var plop
    @State private var open = false

    var body: some View {
        WordButton(say("끊기"), step: .sub) { open = true }
            .popup($open) {
                MenuList([MenuItem(say("끊기"), again: say("PR과 검사를 보려면 다시 로그인해야 해요")) { plop.signOutGitHub() }])
            }
    }
}

/// 코드를 복사하고, GitHub 을 열고, 붙여 넣는다.
private struct LoginSteps: View {
    let code: LoginCode
    @Environment(\.openURL) private var link

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            Text(say("GitHub을 열고 이 코드를 넣어 주세요")).type(.row).foregroundStyle(Tone.text)
            Text(verbatim: code.code).type(.big).monospaced().foregroundStyle(Tone.strong).textSelection(.enabled)
            HStack(spacing: Space.medium) {
                ThinkingDots()
                Text(say("넣고 나면 저절로 이어져요")).type(.sub).foregroundStyle(Tone.faint)
                Spacer(minLength: 0)
                GlassButton(say("복사하고 열기"), .copy, .main, size: .small) {
                    Sender.copy(code.code)
                    link(code.url)
                }
            }
        }
        .padding(Space.card)
        .background(Tone.card, in: RoundedRectangle(cornerRadius: Round.large, style: .continuous))
    }
}
