import PlopData
import PlopDesign
import PlopStore
import PlopWater
import SwiftUI

/// 밝기, 글자, 말, 소리.
struct LookPage: View {
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system
    @AppStorage(Taste.Key.size) private var size = Taste.Size.first
    @AppStorage(Taste.Key.loudness) private var loudness = Taste.Loudness.usual
    @AppStorage(Taste.Key.pack) private var pack = WaterSound.Pack.bubble
    @AppStorage(Taste.Key.touches) private var touches = true
    @AppStorage(Taste.Key.language) private var language = Language.system
    @State private var hasSpoken = false
    @Environment(Plop.self) private var plop

    var body: some View {
        SettingPage(say("화면 및 소리")) {
            SettingGroup(say("화면"), hint: hasSpoken ? say("언어는 plop 을 껐다 켜면 바뀌어요.") : nil) {
                ValueRow(say("밝기"), $light, Taste.Light.allCases.map { Choice($0, $0.name) }).here("light")
                ValueRow(say("글자 크기"), $size, Taste.Size.all.map { Choice($0, $0.name) }).here("size")
                ValueRow(say("언어"), Binding { language } set: { speak($0) }, Language.allCases.map { Choice($0, $0.name) }).here("language")
            }
            SettingGroup(say("물방울")) {
                ValueRow(say("소리"), $loudness, Taste.Loudness.allCases.map { Choice($0, $0.name) }).here("sound")
                if loudness != .off {
                    ValueRow(say("소리 종류"), $pack, WaterSound.Pack.allCases.map { Choice($0, Self.name($0)) }).here("pack")
                }
                if !Taste.isMac { SwitchRow(say("진동"), $touches).here("touch") }
            }
            SettingGroup(say("결과를 알려 주는 만큼")) {
                ForEach(Depth.allCases, id: \.self) { depth in
                    PickRow(depth.name, Self.about(depth), isPicked: depth == plop.settings.depth) { plop.set(depth: depth) }
                }
            }
            .here("depth")
        }
    }

    private func speak(_ new: Language) {
        guard new != language else { return }
        language = new
        Taste.speak(new)
        plop.set(language: new)
        hasSpoken = true
    }

    private static func name(_ pack: WaterSound.Pack) -> String {
        switch pack {
        case .bubble: say("물방울")
        case .acorn: say("도토리")
        case .island: say("구름섬")
        }
    }

    private static func about(_ depth: Depth) -> String {
        switch depth {
        case .easy: say("무엇이 됐는지만 쉬운 말로")
        case .mid: say("바뀐 파일의 이름까지")
        case .pro: say("과정과 명령까지 모두. 자세한 설정도 보여요")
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
            SettingItem(.look, at: "light", say("밝기"), say("다크 모드 라이트 어둡게 밝게 화면 스타일 테마")),
            SettingItem(.look, at: "size", say("글자 크기"), say("큰 글씨 폰트 텍스트")),
            SettingItem(.look, at: "language", say("언어"), "한국어 영어 English Korean Language"),
            SettingItem(.look, at: "sound", say("물방울 소리"), say("효과음 음소거 볼륨 소리 종류")),
            SettingItem(.look, at: "depth", say("결과를 알려 주는 만큼"), say("자세히 쉽게 전문가 결과 보고 요약")),
        ]
        return Taste.isMac ? all : all + [SettingItem(.look, at: "touch", say("진동"), say("햅틱 톡"))]
    }
}

#Preview { SettingView(.look).furnished(by: .sample) }
