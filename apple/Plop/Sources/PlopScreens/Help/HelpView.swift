import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 도움말: 할 수 있는 것과 달라진 것, 처음 안내, 의견. 물어보기와 단축키, 안 될 때는 더 보기 안에 있다.
public struct HelpView: View {
    @Environment(\.shortcuts) private var shortcuts
    @Environment(Plop.self) private var plop
    @Environment(\.openURL) private var open
    @Environment(\.go) private var go
    @State private var isBundling = false

    public init() {}

    public var body: some View {
        SettingsFrame(.help) {
            SettingPage(say("도움말")) {
                SettingGroup {
                    page(say("할 수 있는 것"), "/can")
                    page(say("이번에 달라진 것"), "/new")
                    #if os(macOS)
                    if !shortcuts.isEmpty {
                        Row(say("단축키"), action: { go(.settings(.about, at: "/keys")) }) { EmptyView() } tail: { KeyCap("⌘/") }
                    }
                    #endif
                    Row(say("처음 안내 다시 보기"), action: { plop.resetFirstRun() })
                    Row(say("의견 보내기"), action: { plop.sendFeedback(open) }) { EmptyView() } tail: {
                        Glyph(.out, pick(10, 12), .semibold).foregroundStyle(Tone.trace)
                    }
                    .help(isMac ? say("GitHub 에 새 글을 열어요. 판 · 기기 · OS 가 채워져요.") : "")
                    Row(say("진단 묶음 만들기"), action: bundle) { EmptyView() } tail: { if isBundling { Wheel() } }
                        .disabled(isBundling || plop.reach == .away)
                        .help(isMac ? say("plop 상태를 글로 모아 복사해요. 비밀 값은 담지 않아요.") : "")
                }
                SettingFold {
                    AskHelp()
                    SettingGroup {
                        if !Taste.isMac, !shortcuts.isEmpty { page(say("단축키"), "/keys") }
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

/// 얇은 테를 두른 글쇠.
struct KeyCap: View {
    private let keys: String

    init(_ keys: String) { self.keys = keys }

    var body: some View {
        Text(verbatim: keys).font(.system(size: 12, weight: .medium, design: .rounded)).foregroundStyle(Tone.text)
            .padding(.horizontal, 8)
            .frame(minWidth: 32, minHeight: 22)
            .overlay { RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Tone.rule, lineWidth: 1) }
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
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Group {
            // 아주 큰 글씨에서 한 줄이면 끝의 단추가 잘린다
            if textSize.isAccessibilitySize {
                VStack(spacing: Space.small) {
                    HStack(spacing: 6) { versions }
                    HStack(spacing: 6) { ways }
                }
            } else {
                HStack(spacing: 6) {
                    versions
                    Text(verbatim: "·")
                    ways
                }
            }
        }
        .buttonStyle(DimStyle())
        .type(12)
        .foregroundStyle(Tone.trace)
        .lineLimit(1)
        .minimumScaleFactor(0.85)
        .frame(maxWidth: .infinity)
        .padding(.top, 22)
    }

    @ViewBuilder private var versions: some View {
        if let core = plop.gear.machine.value?.version {
            Text(verbatim: "plop \(core)")
            Text(verbatim: "·")
        }
        Text(say("앱 \(Bundle.main.version)"))
    }

    @ViewBuilder private var ways: some View {
        Button(pick(say("누리집"), say("홈페이지"))) { Feedback.home.map { open($0) } }
        Text(verbatim: "·")
        Button(say("GitHub 에 별 주기")) { Feedback.code.map { open($0) } }
    }
}

/// 공개 저장소의 새 글. 판과 기기, 운영체제만 적고 올리는 것은 사람이 한다.
enum Feedback {
    static let home = URL(string: "https://plop.sungdong.app")
    static let code = URL(string: "https://github.com/tjdejdsla-star/plop")

    static func url(core: String?, title: String, more: String?) -> URL? {
        let os = ProcessInfo.processInfo.operatingSystemVersion
        let device = Taste.isMac ? "Mac" : "iPhone"
        let facts = [
            say("판: \([core.map { "plop \($0)" }, say("앱 \(Bundle.main.version)")].compactMap(\.self).joined(separator: " · "))"),
            say("기기: \(device)"), "OS: \(os.majorVersion).\(os.minorVersion).\(os.patchVersion)",
        ]
        let body = say("무엇이 불편했나요?") + "\n\n\n---\n" + facts.map { "- " + $0 }.joined(separator: "\n") + (more.map { "\n\n" + $0 } ?? "")
        return code?.appending(path: "issues/new").appending(queryItems: [URLQueryItem(name: "title", value: title), URLQueryItem(name: "body", value: body)])
    }
}

#Preview { HelpView().environment(\.shortcuts, Shortcuts.example).furnished(by: .sample) }
