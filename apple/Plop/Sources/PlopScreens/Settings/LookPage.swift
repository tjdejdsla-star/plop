import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 밝기, 글자, 말, 소리. 한 겹 아래에 소리 고르기와 더 편하게 쓰기가 있다.
struct LookPage: View {
    @Environment(\.settingAt) private var at

    var body: some View {
        switch at {
        case "/packs"?: PackPage()
        case "/easier"?: EasierPage()
        default: LookHome()
        }
    }
}

private struct LookHome: View {
    @AppStorage(Taste.Key.steps) private var steps = Taste.Steps.folded
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system
    @AppStorage(Taste.Key.size) private var size = Taste.Size.first
    @AppStorage(Taste.Key.loudness) private var loudness = Taste.Loudness.usual
    @AppStorage(Taste.Key.pack) private var pack = WaterSound.Pack.bubble
    @AppStorage(Taste.Key.touch) private var touch = Taste.Touch.low
    @AppStorage(Taste.Key.language) private var language = Language.system
    @State private var hasSpoken = false
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    #if os(macOS)
    @State private var sample = WaterSample()
    #endif

    var body: some View {
        SettingPage(Place.Setting.look.title) {
            SettingGroup(Taste.isMac ? say("이 Mac") : say("이 기기")) {
                if Taste.isMac { ValueRow(say("보기 방식"), $manner, Taste.Manner.allCases.map { Choice($0, $0.name) }).here("manner") }
                ValueRow(say("결과 보기"), $steps, Taste.Steps.allCases.map { Choice($0, $0.name) }, sub: isMac ? say("결과를 열 때 작업 과정을 펼칠지 정해요") : nil).here("steps")
                ValueRow(say("화면 스타일"), $light, Taste.Light.allCases.map { Choice($0, $0.name) }).here("light")
                ValueRow(say("소리"), $loudness, Taste.Loudness.allCases.map { Choice($0, $0.name) }, sub: isMac ? say("방울을 조작하거나 알림이 올 때만 소리가 나요") : nil)
                    .here("sound")
                if !Taste.isMac { ValueRow(say("진동"), $touch, Taste.Touch.allCases.map { Choice($0, $0.name) }).here("touch") }
                #if os(macOS)
                ValueRow(
                    say("소리 종류"), Binding { pack } set: { hear($0) }, WaterSound.Pack.allCases.map { Choice($0, $0.name) },
                    sub: loudness == .off ? say("지금은 소리가 꺼져 있어요") : say("같은 소리를 다시 골라 들어볼 수 있어요"), look: .again)
                #else
                Row(say("소리 종류"), note: pack.name, opens: true, action: { go(.settings(.look, at: "/packs")) })
                #endif
            }
            SettingGroup(say("모든 기기"), hint: Taste.isMac ? nil : Self.about(plop.settings.depth)) {
                ValueRow(
                    say("결과 보고"), Binding { plop.settings.depth } set: { plop.set(depth: $0) }, Depth.allCases.map { Choice($0, $0.name) },
                    sub: isMac ? Self.about(plop.settings.depth) : nil
                )
                .here("depth")
            }
            if !Taste.isMac { SettingGroup { Row(say("더 편하게 쓰기"), opens: true, action: { go(.settings(.look, at: "/easier")) }) } }
            SettingFold(holding: ["size", "language"]) {
                SettingGroup(hint: hasSpoken ? say("언어는 plop 을 껐다 켜면 바뀌어요.") : nil) {
                    ValueRow(say("글자 크기"), $size, Taste.Size.all.map { Choice($0, $0.name) }).here("size")
                    ValueRow(say("언어"), Binding { language } set: { speak($0) }, Language.allCases.map { Choice($0, $0.name) }).here("language")
                }
            }
        }
    }

    private func speak(_ new: Language) {
        guard new != language else { return }
        language = new
        Taste.speak(new)
        plop.set(language: new)
        hasSpoken = true
    }

    #if os(macOS)
    /// 고르면 바로 들린다.
    private func hear(_ new: WaterSound.Pack) {
        pack = new
        sample.play(WaterSound(pack: new, volume: loudness.volume))
    }
    #endif

    private static func about(_ depth: Depth) -> String {
        switch depth {
        case .easy: say("쉬운 말로 결과를 요약해요.")
        case .mid: say("요약에 파일 이름을 포함해요.")
        case .pro: say("파일 위치와 실행한 명령, 출처까지 포함해요.")
        }
    }
}

/// 물방울과 알림에 함께 쓰는 소리. 고르면 바로 들린다.
private struct PackPage: View {
    @AppStorage(Taste.Key.loudness) private var loudness = Taste.Loudness.usual
    @AppStorage(Taste.Key.pack) private var pack = WaterSound.Pack.bubble
    @State private var sample = WaterSample()

    var body: some View {
        SettingPage(
            say("소리 종류"),
            lead: loudness == .off ? say("지금은 소리가 꺼져 있어요.") : say("눌러서 소리를 골라 보세요. 같은 소리를 다시 눌러도 들을 수 있어요.")
        ) {
            SettingGroup {
                ForEach(WaterSound.Pack.allCases, id: \.self) { one in
                    PickRow(one.name, one.about, isPicked: one == pack) {
                        pack = one
                        sample.play(WaterSound(pack: one, volume: loudness.volume))
                    }
                }
            }
        }
    }
}

/// plop 을 더 가까이 두는 길들.
private struct EasierPage: View {
    var body: some View {
        SettingPage(say("더 편하게 쓰기")) {
            SettingGroup(icons: true) {
                way(.who, say("AI 연결"), say("설정 › AI·계정 › 계정 추가. Mac에서 로그인 후 새로고침"))
                way(.reply, say("진행 상황"), say("작업실 › 스레드"))
                way(.mac, say("Mac 화면 보기"), say("같은 Wi-Fi에서 연결. 외부에서는 두 기기의 Tailscale에 같은 계정으로 로그인"))
                way(.tiles, say("위젯"), say("홈 화면 길게 누르기 › 편집 › 위젯 추가 › plop"))
                way(.press, say("동작 버튼"), say("설정 › 동작 버튼 › 제어 › plop에 쓰기"))
                way(.share, say("공유 메뉴"), say("공유 › 기타 › 편집 › plop"))
                way(.lock, say("잠금 화면"), say("잠금 화면 길게 누르기 › 사용자화 › 위젯 추가 › plop"))
            }
        }
    }

    private func way(_ icon: Icon, _ title: String, _ how: String) -> some View {
        HStack(spacing: 14) {
            Glyph(icon, 15).foregroundStyle(Tone.muted).frame(width: PlopDesign.Mark.slot)
            VStack(alignment: .leading, spacing: 4) {
                Text(title).type(.row).foregroundStyle(Tone.text)
                Text(how).type(.sub).foregroundStyle(Tone.muted)
            }
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, Space.row)
        .padding(.vertical, 8)
        .frame(minHeight: 60)
        .accessibilityElement(children: .combine)
    }
}

extension WaterSound.Pack {
    var name: String {
        switch self {
        case .bubble: say("물방울")
        case .acorn: say("도토리")
        case .island: say("구름섬")
        }
    }

    var about: String {
        switch self {
        case .bubble: say("깊은 물속에서 기포가 올라오듯 낮고 둥글게 퐁 울려요.")
        case .acorn: say("속이 빈 나무를 작은 채로 통통 두드려요.")
        case .island: say("보드라운 화음이 둥실 떠올라 짧은 가락으로 맺혀요.")
        }
    }
}

extension Language {
    /// 언어의 이름은 어느 말로 보고 있어도 제 말로 적는다.
    var name: String {
        switch self {
        case .system: say("시스템과 같게")
        case .korean: "한국어"
        case .english: "English"
        }
    }
}

nonisolated extension SettingItem {
    static var look: [SettingItem] {
        let all = [
            SettingItem(.look, at: "steps", say("결과 보기"), say("과정 펼치기 간단히 파일명 자세히")),
            SettingItem(.look, at: "light", say("화면 스타일"), say("다크 모드 라이트 어둡게 밝게 밝기 테마")),
            SettingItem(.look, at: "size", say("글자 크기"), say("큰 글씨 폰트 텍스트")),
            SettingItem(.look, at: "language", say("언어"), "한국어 영어 English Korean Language"),
            SettingItem(.look, at: "sound", say("소리"), say("효과음 음소거 볼륨")),
            SettingItem(.look, at: "/packs", say("소리 종류"), say("물방울 도토리 구름섬 효과음 재질")),
            SettingItem(.look, at: "depth", say("결과 보고"), say("자세히 쉽게 전문가 요약")),
        ]
        guard !Taste.isMac else { return [SettingItem(.look, at: "manner", say("보기 방식"), say("간단히 자세히 활동 칸"))] + all }
        return all + [
            SettingItem(.look, at: "touch", say("진동"), say("햅틱 톡")),
            SettingItem(.look, at: "/easier", say("더 편하게 쓰기"), say("위젯 동작 버튼 공유 잠금 화면")),
        ]
    }
}

#Preview { SettingView(.look).furnished(by: .sample) }
