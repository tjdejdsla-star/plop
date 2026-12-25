import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 왼쪽 메뉴. 고른 것만 속이 차고 또렷하다. 작업실·내 차례·기록은 목록만 바꾸고 하던 일은 그대로 둔다.
struct Rail: View {
    let studio: Studio
    @Environment(Plop.self) private var plop

    var body: some View {
        let turns = plop.work.count
        VStack(spacing: 2) {
            ForEach(Studio.Menu.allCases) { menu in
                RailButton(menu.title, menu.icon, isOn: studio.scene.menu == menu && !isSetting, count: menu == .turns ? turns : 0, keys: Deed(rawValue: menu.rawValue)?.sign) {
                    studio.pick(menu, room: studio.project(plop))
                }
            }
            Spacer(minLength: Space.small)
            Button { studio.over = .keys } label: { Glyph(.keyboard, 15).foregroundStyle(Tone.muted).frame(width: 56, height: 40) }
                .buttonStyle(DeskStyle(radius: 12))
                .help(say("단축키"))
                .accessibilityLabel(say("단축키"))
            RailButton(say("설정"), .settings, isOn: isSetting, keys: Deed.settings.sign) { studio.go(.settings(nil)) }
        }
        .padding(.top, 7)
        .padding(.bottom, 8)
        .frame(width: Extent.rail)
    }

    private var isSetting: Bool { if case .settings = studio.over { true } else { false } }
}

private struct RailButton: View {
    private let title: String
    private let icon: Icon
    private let isOn: Bool
    private let count: Int
    private let keys: String?
    private let press: () -> Void

    init(_ title: String, _ icon: Icon, isOn: Bool, count: Int = 0, keys: String?, press: @escaping () -> Void) {
        (self.title, self.icon, self.isOn, self.count, self.keys, self.press) = (title, icon, isOn, count, keys, press)
    }

    var body: some View {
        Button(action: press) {
            VStack(spacing: 5) {
                Glyph(icon == .history && isOn ? .clock : icon, size, isOn && icon != .settings ? .semibold : .regular, filled: isOn).frame(width: 24, height: 20)
                Text(title).type(11, isOn ? .bold : .medium).tracking(-0.1).lineLimit(1).minimumScaleFactor(0.88)
            }
            .frame(width: 56, height: 52)
            .overlay(alignment: .topLeading) { if count > 0 { badge } }
        }
        .buttonStyle(DeskStyle(chosen: isOn, radius: 12))
        .help(keys ?? "")
        .accessibilityLabel(count > 0 ? say("\(title) \(count)개") : title)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    /// 직접 그린 그림은 판의 크기가 저마다 달라 눈에 같아 보이게 맞춘다.
    private var size: CGFloat {
        switch icon {
        case .plop: 17.2
        case .work: 15.7
        case .memo where isOn: 16
        default: 16.5
        }
    }

    /// 바닥색 테두리가 그림과 숫자를 가른다.
    private var badge: some View {
        Text(count > 99 ? "99+" : "\(count)").type(11, .semibold).monospacedDigit()
            .foregroundStyle(Tone.turnInk)
            .padding(.horizontal, 5)
            .frame(minWidth: 17, minHeight: 17, maxHeight: 17)
            .background(Tone.turnFill, in: Capsule())
            .background { Capsule().fill(Tone.desk).padding(-2) }
            .fixedSize()
            .contentTransition(.numericText(value: Double(count)))
            .offset(x: 33, y: 3)
    }
}

private extension Studio.Menu {
    var icon: Icon {
        switch self {
        case .home: .plop
        case .bench: .work
        case .turns: .tray
        case .memos: .memo
        case .made: .made
        case .auto: .auto
        case .record: .history
        }
    }

    var title: String {
        switch self {
        case .home: say("홈")
        case .bench: say("작업실")
        case .turns: say("내 차례")
        case .memos: say("메모")
        case .made: say("만든 것")
        case .auto: say("자동화")
        case .record: say("기록")
        }
    }
}
