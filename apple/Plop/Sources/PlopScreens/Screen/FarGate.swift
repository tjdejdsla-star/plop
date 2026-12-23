#if os(iOS)
import PlopDesign
import SwiftUI

/// 화면이 열리기 앞의 쪽들: 안내, 로그인, 기다림, 이을 수 없는 까닭.
struct FarGate: View {
    let sight: Far.Sight

    var body: some View {
        switch sight.phase {
        case .looking: SkeletonRows(3).padding(Space.side)
        case .guide: FarGuide(sight: sight)
        case .login(let why): FarLogin(sight: sight, why: why)
        case .joining, .live: FarWait(words: say("Mac 화면에 잇는 중"))
        case .lost(let lost):
            Blank(lost.title, .mac, sub: lost.sub) {
                if lost.canRetry { GlassButton(say("다시 해 보기"), .retry, .main) { Task { await sight.look() } } }
            }
        }
    }
}

struct FarWait: View {
    let words: String

    var body: some View {
        VStack(spacing: Space.medium) {
            ThinkingDots().accessibilityHidden(true)
            Text(words).type(.sub, .medium).foregroundStyle(Tone.muted)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityElement(children: .combine)
    }
}

private struct FarGuide: View {
    let sight: Far.Sight

    var body: some View {
        Column {
            VStack(alignment: .leading, spacing: Space.group) {
                Text(say("아이폰에서 Mac 화면을 보고 눌러요")).type(.title).foregroundStyle(Tone.strong)
                VStack(alignment: .leading, spacing: Space.large) {
                    line(.key, say("Mac 에 로그인하는 암호를 한 번 물어요"), say("암호는 이 아이폰에서 잠겨 Mac 으로만 가요"))
                    line(.mac, say("보는 동안 Mac 에 표시가 떠요"), say("Mac 과 아이폰 어디에서나 바로 끊을 수 있어요"))
                    line(.phone, say("이어 둔 이 아이폰만 볼 수 있어요"), say("같은 Wi-Fi 나 Tailscale 로만 이어져요"))
                }
                GlassButton(say("이어서"), nil, .main, wide: true) { sight.agree() }
            }
            .padding(.vertical, Space.wide)
        }
    }

    private func line(_ icon: Icon, _ title: String, _ sub: String) -> some View {
        HStack(alignment: .top, spacing: Space.medium) {
            Glyph(icon, 20).foregroundStyle(Tone.muted).frame(width: 28).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                Text(title).type(.body, .medium).foregroundStyle(Tone.strong)
                Text(sub).type(.sub).foregroundStyle(Tone.muted)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

private struct FarLogin: View {
    let sight: Far.Sight
    let why: String?
    @State private var user = ""
    @State private var password = ""
    @State private var keeps = true
    @State private var isAtUser = false
    @State private var isAtPassword = false

    private var isReady: Bool { !user.trimmingCharacters(in: .whitespaces).isEmpty && !password.isEmpty }

    var body: some View {
        Column {
            VStack(alignment: .leading, spacing: Space.large) {
                Text(say("Mac 에 로그인할 때 쓰는 이름과 암호를 적어 주세요")).type(.body).foregroundStyle(Tone.muted)
                VStack(spacing: Space.small) {
                    Field($user, say("Mac 이름"), .person, focus: $isAtUser) { isAtPassword = true }
                        .textContentType(.username)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    Field($password, say("Mac 암호"), .key, secret: true, problem: why, focus: $isAtPassword, done: enter)
                        .textContentType(.password)
                }
                SwitchRow(say("Face ID 로 다시 열기"), $keeps, sub: say("이 아이폰의 열쇠고리에만 두어요"))
                GlassButton(say("화면 열기"), nil, .main, wide: true, action: enter).disabled(!isReady)
                if sight.hasKept, why == nil {
                    GlassButton(say("Face ID 로 열기"), .key, wide: true) { Task { await sight.unlock() } }
                }
            }
            .padding(.vertical, Space.wide)
        }
        .onAppear {
            user = sight.user
            if user.isEmpty { isAtUser = true } else if !sight.hasKept || why != nil { isAtPassword = true }
        }
    }

    private func enter() {
        guard isReady else { return }
        sight.enter(Far.Login(user: user.trimmingCharacters(in: .whitespaces), password: password), keep: keeps)
        password = ""
    }
}
#endif
