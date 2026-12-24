import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 도움말에서 들어가는 쪽들.
struct AboutPage: View {
    @Environment(\.settingAt) private var at
    @Environment(\.shortcuts) private var shortcuts

    var body: some View {
        switch at {
        case "/can"?: CanPage()
        case "/new"?: NewPage()
        case "/keys"?: SettingPage(say("단축키")) { KeysPart(groups: shortcuts) }
        case "/fix"?: SettingPage(say("안 될 때")) { FixPart() }
        default: AboutHome()
        }
    }
}

/// 판, 라이선스, 개인정보, 소스, 함께 쓴 것들.
private struct AboutHome: View {
    @State private var showsParts = false
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        SettingPage(say("plop 에 대해")) {
            SettingGroup {
                Row(say("이 앱")) {} tail: { value(Bundle.main.version) }
                if let version = plop.gear.machine.value?.version { Row(say("컴퓨터의 본체")) {} tail: { value(version) } }
                if let copied {
                    Row(say("판 번호 복사"), .copy, action: {
                        Sender.copy(copied)
                        plop.remark(say("복사했어요"))
                    })
                }
            }
            SettingGroup(hint: say("plop 은 누구나 고쳐 쓸 수 있는 공개 소프트웨어예요. 맡긴 일과 기록은 이 컴퓨터에만 남아요.")) {
                link(say("홈페이지"), "https://plop.sungdong.app")
                link(say("개인정보"), "https://plop.sungdong.app/privacy")
                link(say("도움과 문의"), "https://plop.sungdong.app/support")
                link(say("소스"), "https://github.com/tjdejdsla-star/plop")
                link(say("라이선스 (MIT)"), "https://github.com/tjdejdsla-star/plop/blob/main/LICENSE")
            }
            SettingGroup(say("함께 쓴 것들"), hint: say("모두 저마다의 라이선스를 따라요.")) {
                Row(showsParts ? say("접기") : say("\(Borrowed.all.count)개 보기"), action: { withAnimation(Move.small) { showsParts.toggle() } })
                if showsParts { ForEach(Borrowed.all) { one in Row(one.id) {} tail: { value(one.terms) } } }
            }
            .here("parts")
        }
        .task { await plop.gear.machine.watch() }
    }

    private var copied: String? {
        plop.gear.machine.value?.version.map { "plop \(Bundle.main.version) / core \($0) / \(ProcessInfo.processInfo.operatingSystemVersionString)" }
    }

    private func value(_ text: String) -> some View { Text(text).type(.sub).foregroundStyle(Tone.faint).textSelection(.enabled) }

    private func link(_ title: String, _ address: String) -> some View {
        Row(title, action: { URL(string: address).map { open($0) } }) {} tail: { Glyph(.open, 13).foregroundStyle(Tone.trace) }
    }
}

/// 본체가 쓰는 꾸러미와 그 라이선스. `windows/Cargo.toml` 이 바뀌면 함께 고친다.
private nonisolated struct Borrowed: Identifiable, Sendable {
    let id: String
    let terms: String

    static let all: [Borrowed] = [
        ("MIT", "axum, bytes, fancy-regex, http-body-util, hyper, hyper-util, portable-pty, rusqlite, tokio, tokio-tungstenite, tower-service, zip"),
        (
            "MIT / Apache-2.0",
            "base64, chacha20poly1305, chrono, flate2, futures-util, getrandom, hmac, image, mdns-sd, parking_lot, regex, serde, serde_json, sha2, ureq, url"
        ),
        ("ISC / Apache-2.0", "aws-lc-rs"),
        ("BSD-3-Clause", "x25519-dalek"),
    ].flatMap { terms, names in names.split(separator: ", ").map { Borrowed(id: String($0), terms: terms) } }.sorted { $0.id < $1.id }
}

nonisolated extension SettingItem {
    static var about: [SettingItem] {
        [
            SettingItem(.about, say("plop 에 대해"), say("버전 판 개인정보 소스 홈페이지 문의")),
            SettingItem(.about, at: "parts", say("함께 쓴 것들"), say("라이선스 오픈소스")),
        ]
    }
}
