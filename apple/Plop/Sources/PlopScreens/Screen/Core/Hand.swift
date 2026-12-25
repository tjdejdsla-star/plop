import CoreGraphics
import Foundation

nonisolated extension Far {
    /// Mac 의 마우스와 글쇠를 움직이는 손. 말한 차례대로 바로 나간다.
    struct Hand: Sendable {
        let road: Road
        let width: Int
        let height: Int

        struct Buttons: OptionSet, Sendable {
            let rawValue: UInt8
            static let left = Buttons(rawValue: 1), right = Buttons(rawValue: 4)
            static let up = Buttons(rawValue: 8), down = Buttons(rawValue: 16), before = Buttons(rawValue: 32), after = Buttons(rawValue: 64)
        }

        func point(_ spot: CGPoint, _ buttons: Buttons = []) {
            let (x, y) = (min(max(Int(spot.x.rounded()), 0), width - 1), min(max(Int(spot.y.rounded()), 0), height - 1))
            road.send(Data([5, buttons.rawValue, UInt8(x >> 8), UInt8(x & 255), UInt8(y >> 8), UInt8(y & 255)]))
        }

        func press(_ key: UInt32, isDown: Bool) {
            road.send(Data([4, isDown ? 1 : 0, 0, 0] + [24, 16, 8, 0].map { UInt8(truncatingIfNeeded: key >> $0) }))
        }

        /// 꾸밈 글쇠를 누른 채 한 번.
        func strike(_ keys: [UInt32], with mods: Set<Mod>) {
            let held = Mod.allCases.filter(mods.contains)
            held.forEach { press($0.key, isDown: true) }
            for key in keys {
                press(key, isDown: true)
                press(key, isDown: false)
            }
            held.reversed().forEach { press($0.key, isDown: false) }
        }
    }

    /// 단추로 걸어 둔 다음 손짓.
    enum Arm: Sendable { case right, double, drag }

    enum Mod: String, CaseIterable, Sendable {
        case command = "⌘", option = "⌥", control = "⌃", shift = "⇧"

        /// Mac 의 화면 공유는 Super 를 command 로, Alt 를 option 으로 읽는다.
        var key: UInt32 {
            switch self {
            case .command: 0xFFEB
            case .option: 0xFFE9
            case .control: 0xFFE3
            case .shift: 0xFFE1
            }
        }
    }

    /// 글과 글쇠를 화면 공유가 아는 번호로.
    enum Keys {
        static let space: UInt32 = 0x20, tab: UInt32 = 0xFF09, escape: UInt32 = 0xFF1B

        static func of(_ key: Term.Key) -> UInt32? {
            switch key {
            case .enter: 0xFF0D
            case .backspace: 0xFF08
            case .tab: tab
            case .escape: escape
            case .left: 0xFF51
            case .up: 0xFF52
            case .right: 0xFF53
            case .down: 0xFF54
            case .home: 0xFF50
            case .end: 0xFF57
            case .pageUp: 0xFF55
            case .pageDown: 0xFF56
            case .delete: 0xFFFF
            default: nil
            }
        }

        static func of(_ letter: Character) -> [UInt32] {
            if letter.isNewline { return [0xFF0D] }
            if letter == "\t" { return [tab] }
            return letter.unicodeScalars.map { scalar in
                switch scalar.value {
                case 0x20...0x7E, 0xA0...0xFF: scalar.value
                default: 0x0100_0000 | scalar.value
                }
            }
        }
    }
}
