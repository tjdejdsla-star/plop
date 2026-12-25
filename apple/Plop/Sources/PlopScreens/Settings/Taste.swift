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
            case .system: say("자동")
            case .light: say("라이트")
            case .dark: say("다크")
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
            case .off: say("끔")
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

    enum Touch: String, CaseIterable, Sendable {
        case off, low, usual

        var name: String {
            switch self {
            case .off: say("끔")
            case .low: say("약하게")
            case .usual: say("보통")
            }
        }

        var force: Double {
            switch self {
            case .off: 0
            case .low: 1
            case .usual: 1.5
            }
        }
    }

    /// 결과를 열었을 때 과정까지 보일지.
    public enum Steps: String, CaseIterable, Sendable {
        case folded, open

        var name: String { self == .folded ? say("간단히") : say("과정 펼치기") }
    }

    /// 남기는 이름들.
    /// Mac 창에 얼마나 많이 늘어놓나. 간단히면 살펴보기에 미리보기만 두고, 활동 칸과 드물게 쓰는 단추를 뺀다.
    public enum Manner: String, CaseIterable, Sendable {
        case simple, detail

        var name: String {
            switch self {
            case .simple: say("간단히")
            case .detail: say("자세히")
            }
        }

        /// 처음 쓰는 사람은 간단히, 쓰던 사람은 자세히. 한 번 정해지면 고칠 때까지 그대로다.
        public static func settle(isNew: Bool) {
            let kept = UserDefaults.standard
            if kept.object(forKey: Key.manner) == nil { kept.set((isNew ? Self.simple : .detail).rawValue, forKey: Key.manner) }
        }
    }

    public enum Key {
        public static let light = "taste.light", manner = "taste.manner"
        static let size = "taste.size", loudness = "taste.loudness", pack = "taste.pack", touch = "taste.touch"
        static let language = "taste.language"
        public static let steps = "taste.steps"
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
        #if DEBUG
        // 연습용 plop 을 누르고 찍는 동안 컴퓨터가 소리를 내지 않는다
        if kept.object(forKey: "port") != nil, kept.object(forKey: Key.loudness) == nil { return WaterSound(volume: 0) }
        #endif
        let loudness = kept.string(forKey: Key.loudness).flatMap(Loudness.init) ?? .usual
        let pack = kept.string(forKey: Key.pack).flatMap(WaterSound.Pack.init) ?? .bubble
        let hour = Calendar.current.component(.hour, from: now)
        return WaterSound(pack: pack, volume: loudness.volume, isNight: hour >= 22 || hour < 7)
    }

    /// 앱의 이름, 아래 탭의 plop, 새 대화를 누르면 나는 한 방울 소리.
    @MainActor public static func drip() { WaterTap.play(sound()) }

    /// 손끝의 톡이 얼마나 센지. 0 이면 없다. 아이폰에만 있다.
    public static var touches: Double { (UserDefaults.standard.string(forKey: Key.touch).flatMap(Touch.init) ?? .low).force }

    static var opensSteps: Bool { UserDefaults.standard.string(forKey: Key.steps) == Steps.open.rawValue }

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
    @AppStorage(Taste.Key.touch) private var touch = Taste.Touch.low
    @Environment(\.dynamicTypeSize) private var usual

    func body(content: Content) -> some View {
        content
            .preferredColorScheme(light.scheme)
            .dynamicTypeSize(size.size ?? usual)
            .environment(\.touches, touch.force)
    }
}
