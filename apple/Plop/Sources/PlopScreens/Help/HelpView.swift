import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 도움말: 할 수 있는 것과 달라진 것, 처음 안내, 의견. 물어보기와 단축키, 안 될 때는 더 보기 안에 있다.
public struct HelpView: View {
    @Environment(\.shortcuts) private var shortcuts
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @State private var isBundling = false

    public init() {}

    public var body: some View {
        SettingsFrame(.help) {
            SettingPage(say("도움말")) {
                SettingGroup {
                    page(say("할 수 있는 것"), "/can")
                    page(say("이번에 달라진 것"), "/new")
                    Row(say("처음 안내 다시 보기"), action: { plop.resetFirstRun() })
                    Row(say("의견 보내기"), action: { Feedback.url(core: plop.gear.machine.value?.version).map { open($0) } }) { EmptyView() } tail: {
                        Glyph(.out, 12, .semibold).foregroundStyle(Tone.trace)
                    }
                    Row(say("진단 묶음 만들기"), action: bundle) { EmptyView() } tail: { if isBundling { PlopDesign.Mark.running } }
                        .disabled(isBundling || plop.reach == .away)
                }
                SettingFold {
                    AskHelp()
                    SettingGroup {
                        if !shortcuts.isEmpty { page(say("단축키"), "/keys") }
                        page(say("안 될 때"), "/fix")
                        page(Place.Setting.report.title, .report)
                        page(Place.Setting.about.title, .about)
                    }
                }
                HelpFoot()
            }
        }
        .task { await plop.gear.machine.watch() }
    }

    private func page(_ title: String, _ at: String) -> HelpDoor { HelpDoor(title: title, place: .settings(.about, at: at)) }
    private func page(_ title: String, _ page: Place.Setting) -> HelpDoor { HelpDoor(title: title, place: .settings(page)) }

    /// 물어볼 때 붙여 넣을 기록. 이 기기의 클립보드에만 담는다.
    private func bundle() {
        isBundling = true
        Task {
            let text = await plop.report(without: [])?.parts.filter(\.isSent).map { "\($0.title)\n\($0.text)" }.joined(separator: "\n\n") ?? ""
            isBundling = false
            guard !text.isEmpty else { return plop.remark(say("진단 묶음을 만들지 못했어요")) }
            Sender.copy(text)
            plop.remark(say("복사했어요. 물어볼 때 붙여 넣어 주세요"))
        }
    }
}

private struct HelpDoor: View {
    let title: String
    let place: Place
    @Environment(\.go) private var go

    var body: some View { Row(title, opens: true, action: { go(place) }) }
}

/// 맨 아래의 판과 바깥 주소.
private struct HelpFoot: View {
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open

    var body: some View {
        HStack(spacing: 6) {
            if let core = plop.gear.machine.value?.version {
                Text(verbatim: "plop \(core)")
                Text(verbatim: "·")
            }
            Text(say("앱 \(Bundle.main.version)"))
            Text(verbatim: "·")
            Button(say("홈페이지")) { open(Feedback.home) }
            Text(verbatim: "·")
            Button(say("GitHub 에 별 주기")) { open(Feedback.code) }
        }
        .buttonStyle(DimStyle())
        .type(.tag, .regular)
        .foregroundStyle(Tone.trace)
        .lineLimit(1)
        .minimumScaleFactor(0.85)
        .frame(maxWidth: .infinity)
        .padding(.top, 22)
    }
}

/// 공개 저장소의 새 글. 판과 기기, 운영체제만 적고 올리는 것은 사람이 한다.
enum Feedback {
    static let home = URL(filePath: "/").site("https://plop.sungdong.app")
    static let code = URL(filePath: "/").site("https://github.com/tjdejdsla-star/plop")

    static func url(core: String?) -> URL? {
        let os = ProcessInfo.processInfo.operatingSystemVersion
        let device = Taste.isMac ? "Mac" : "iPhone"
        let facts = [
            say("판: \([core.map { "plop \($0)" }, say("앱 \(Bundle.main.version)")].compactMap(\.self).joined(separator: " · "))"),
            say("기기: \(device)"), "OS: \(os.majorVersion).\(os.minorVersion).\(os.patchVersion)",
        ]
        let body = say("무엇이 불편했나요?") + "\n\n\n---\n" + facts.map { "- " + $0 }.joined(separator: "\n")
        return code.appending(path: "issues/new").appending(queryItems: [URLQueryItem(name: "title", value: say("의견")), URLQueryItem(name: "body", value: body)])
    }
}

private extension URL {
    /// 적어 둔 주소가 잘못되면 이 파일 주소가 남는다.
    func site(_ address: String) -> URL { URL(string: address) ?? self }
}

#Preview { HelpView().environment(\.shortcuts, Shortcuts.example).furnished(by: .sample) }
