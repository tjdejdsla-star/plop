#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 브라우저에서 Google 로그인을 마칠 때까지 기다리는 쪽. 이 쪽만 닫으면 로그인은 이어지고, 연결 취소를 눌러야 그만둔다.
struct GoogleWait: View {
    private static let root = "/google/"
    private let label: String
    private let services: [String]
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var openURL
    @Environment(\.appearsActive) private var isFront
    @Environment(\.go) private var go
    @State private var line = say("Google 로그인 창을 열고 있어요.")
    @State private var door: GoogleDoor?
    @State private var isWaiting = true
    @State private var isHelpOpen = false
    @State private var turn = 0

    init?(at: String) {
        guard at.hasPrefix(Self.root) else { return nil }
        let parts = at.dropFirst(Self.root.count).split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false)
        services = parts.first.map { $0.split(separator: ",").map(String.init) } ?? []
        label = parts.count > 1 ? String(parts[1]) : ""
    }

    var body: some View {
        AccountPaper(say("Google 계정 연결")) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 10) {
                    if isWaiting { ProgressView().controlSize(.small) }
                    Text(line).type(.value, .medium).foregroundStyle(Tone.strong).fixedSize(horizontal: false, vertical: true)
                }
                Button { isHelpOpen.toggle() } label: { Text(say("Google 화면에 \"액세스 차단됨\"이 떠요")).type(.sub).underline().foregroundStyle(Tone.faint) }
                    .buttonStyle(.plain)
                    .accessibilityValue(isHelpOpen ? say("펼침") : say("접힘"))
                if isHelpOpen { help }
                buttons.padding(.top, 4)
            }
            .paperSide()
            .padding(.top, 14)
        }
        .task(id: turn) { await run() }
        .onChange(of: isFront) { if isFront { Task { await check() } } }
    }

    @ViewBuilder private var help: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(say("Google Cloud 앱이 테스트 상태면 등록한 사람만 더할 수 있고 7일마다 연결이 끊겨요. 대상 화면에서 테스트 사용자에 그 주소를 넣거나 앱을 게시하세요. 학교·회사 계정은 관리자가 막았을 수도 있어요."))
                .fixedSize(horizontal: false, vertical: true)
            if let url = URL(string: "https://console.cloud.google.com/auth/audience") {
                Link(destination: url) { Text(say("대상 화면 열기")).underline() }.buttonStyle(.plain)
            }
        }
        .type(.sub)
        .foregroundStyle(Tone.faint)
    }

    private var buttons: some View {
        HStack(spacing: 10) {
            Button(isWaiting ? say("연결 취소") : say("닫기")) {
                if isWaiting { Task { _ = await plop.google(.cancel) } }
                go(.settings(.ai))
            }
            .buttonStyle(.glass)
            Button(isWaiting ? say("다시 열기") : say("다시 시도")) {
                if !isWaiting { turn += 1 } else if let url = door?.url { open(url) }
            }
            .buttonStyle(.glassProminent)
            .disabled(isWaiting && door == nil)
        }
    }

    private func run() async {
        (line, isWaiting, door) = (say("Google 로그인 창을 열고 있어요."), true, nil)
        do throws(Fault) {
            let new = try await plop.joinGoogle(label: label, services: services)
            guard let url = new.url, url.scheme == "https", url.host() == "accounts.google.com" else { return stop(say("Google 로그인 주소를 받지 못했어요.")) }
            door = new
            line = say("브라우저에서 Google 로그인을 마쳐 주세요.")
            open(url)
        } catch {
            return stop(error.line)
        }
        let last = Date.now.addingTimeInterval(330)
        while isWaiting, !Task.isCancelled {
            try? await Task.sleep(for: .seconds(3))
            await check()
            if isWaiting, Date.now > last { stop(say("연결 시간이 지났어요. 다시 시도해 주세요.")) }
        }
    }

    /// 로그인을 마친 것은 본체만 안다. 본체가 다시 켜지는 중이면 다음 차례에 다시 본다.
    private func check() async {
        guard isWaiting, let door, let book = await plop.googleNow() else { return }
        guard let last = book.last else { return stop(say("연결이 끊겼어요. 다시 시도해 주세요.")) }
        guard last.id == door.id else { return stop(say("다른 창에서 연결을 새로 시작했어요.")) }
        switch last.state {
        case .waiting: return
        case .done:
            isWaiting = false
            if let words = last.line { plop.tell(words) }
            go(.settings(.ai))
        case .over: stop(last.line ?? say("연결하지 못했어요. 다시 시도해 주세요."))
        }
    }

    private func stop(_ words: String) { (line, isWaiting, door) = (words, false, nil) }

    private func open(_ url: URL) {
        #if DEBUG
        // 연습용 본체로 눌러 볼 때 진짜 브라우저를 띄우지 않는다
        guard Trial.links else { return }
        #endif
        openURL(url)
    }
}
#endif
