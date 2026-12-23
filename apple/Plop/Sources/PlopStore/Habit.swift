import Foundation

/// 이 Mac 에서 창 밖의 것들을 어떻게 둘지. 설정 화면과 앱의 틀이 같은 이름으로 읽고 쓴다(`@AppStorage(Habit.island)`).
public nonisolated enum Habit {
    /// 노치에 지금 하는 일을 보인다. 적힌 것이 없으면 켠 것이다.
    public static let island = "island.on"
    /// 한 줄 창을 부르는 글쇠. 값은 `Summon` 의 이름.
    public static let summon = "quick.key"

    public static var showsIsland: Bool { UserDefaults.standard.object(forKey: island) as? Bool ?? true }
}

/// 어느 앱에 있든 한 줄 창을 부르는 글쇠.
public nonisolated enum Summon: String, CaseIterable, Sendable {
    case optionSpace, controlSpace, optionCommandSpace, off

    public static var current: Self { UserDefaults.standard.string(forKey: Habit.summon).flatMap(Self.init) ?? .optionSpace }

    public var sign: String? {
        switch self {
        case .optionSpace: "⌥Space"
        case .controlSpace: "⌃Space"
        case .optionCommandSpace: "⌥⌘Space"
        case .off: nil
        }
    }
}
