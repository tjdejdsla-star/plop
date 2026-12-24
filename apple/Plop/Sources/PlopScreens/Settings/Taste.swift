import PlopData
import PlopDesign
import PlopWater
import SwiftUI

/// 이 기기에서 보이고 들리는 방식. 컴퓨터에 맡기지 않고 기기마다 따로 남긴다.
///
///     앱의 맨 바깥(`furnished`)이 밝기와 글자 크기를 건다.
///     물방울이 있는 화면은 `Taste.sound` 와 `Taste.touches` 를 물에 전한다.
public nonisolated enum Taste {
    public enum Light: String, CaseIterable, Sendable {
        case system, light, dark

        public var name: String {
            switch self {
            case .system: say("시스템과 같게")
            case .light: say("밝게")
            case .dark: say("어둡게")
            }
        }

        var scheme: ColorScheme? {
            switch self {
            case .system: nil
            case .light: .light
            case .dark: .dark
            }
        }
    }

    enum Size: String, CaseIterable, Sendable {
        case system, small, usual, large, huge

        /// Mac 에는 시스템의 글자 크기가 없어 "보통"이 처음이다.
        static let all: [Size] = isMac ? [.small, .usual, .large, .huge] : [.system, .small, .usual, .large, .huge]
        static let first: Size = isMac ? .usual : .system

        var name: String {
            switch self {
            case .system: say("시스템과 같게")
            case .small: say("작게")
            case .usual: say("보통")
            case .large: say("크게")
            case .huge: say("아주 크게")
            }
        }

        var size: DynamicTypeSize? {
            switch self {
            case .system: nil
            case .small: .small
            case .usual: isMac ? nil : .large
            case .large: .xLarge
            case .huge: .xxxLarge
            }
        }
    }

    enum Loudness: String, CaseIterable, Sendable {
        case off, soft, usual, loud

        var name: String {
            switch self {
            case .off: say("끄기")
            case .soft: say("작게")
            case .usual: say("보통")
            case .loud: say("크게")
            }
        }

        var volume: Double {
            switch self {
            case .off: 0
            case .soft: 0.5
            case .usual: 1
            case .loud: 1.5
            }
        }
    }

    /// 남기는 이름들.
    public enum Key {
        public static let light = "taste.light"
        static let size = "taste.size", loudness = "taste.loudness", pack = "taste.pack", touches = "taste.touches"
        static let language = "taste.language"
    }

    static let isMac: Bool = {
        #if os(macOS)
        true
        #else
        false
        #endif
    }()

    /// 물방울이 낼 소리. 밤에는 작고 부드럽게.
    public static func sound(now: Date = .now) -> WaterSound {
        let kept = UserDefaults.standard
        let loudness = kept.string(forKey: Key.loudness).flatMap(Loudness.init) ?? .usual
        let pack = kept.string(forKey: Key.pack).flatMap(WaterSound.Pack.init) ?? .bubble
        let hour = Calendar.current.component(.hour, from: now)
        return WaterSound(pack: pack, volume: loudness.volume, isNight: hour >= 22 || hour < 7)
    }

    /// 손끝의 톡. 아이폰에만 있다.
    public static var touches: Bool { UserDefaults.standard.object(forKey: Key.touches) as? Bool ?? true }

    /// 이 기기의 앱이 쓰는 말. nil 이면 시스템을 따른다. 앱을 다시 열어야 바뀐다.
    static func speak(_ language: Language) {
        let kept = UserDefaults.standard
        if language == .system { kept.removeObject(forKey: "AppleLanguages") } else { kept.set([language.rawValue], forKey: "AppleLanguages") }
    }
}

extension View {
    /// 고른 밝기와 글자 크기, 진동을 앱 전체에 건다.
    func tasted() -> some View { modifier(Tasted()) }
}

private struct Tasted: ViewModifier {
    @AppStorage(Taste.Key.light) private var light = Taste.Light.system
    @AppStorage(Taste.Key.size) private var size = Taste.Size.first
    @AppStorage(Taste.Key.touches) private var touches = true
    @Environment(\.dynamicTypeSize) private var usual

    func body(content: Content) -> some View {
        content
            .preferredColorScheme(light.scheme)
            .dynamicTypeSize(size.size ?? usual)
            .environment(\.touches, touches)
    }
}
