import PlopDesign
import PlopScreens
import SwiftUI

/// 왼쪽 메뉴. 고른 것만 속이 차고 또렷하다.
struct Rail: View {
    let studio: Studio
    let turns: Int
    private static let bottom: [Studio.Menu] = [.help, .settings]

    var body: some View {
        VStack(spacing: 2) {
            ForEach(Studio.Menu.allCases.filter { !Self.bottom.contains($0) }) { item($0) }
            Spacer(minLength: Space.small)
            ForEach(Self.bottom) { item($0) }
        }
        .padding(.vertical, 7)
        .frame(width: Extent.rail)
    }

    private func item(_ menu: Studio.Menu) -> some View {
        let isChosen = studio.scene.menu == menu
        return Button { studio.pick(menu) } label: {
            VStack(spacing: 5) {
                Glyph(menu.icon, 17, isChosen ? .semibold : .regular, filled: isChosen).frame(width: 24, height: 20)
                // 굵기는 바꾸지 않는다. 영어의 긴 이름이 골라질 때마다 줄거나 잘린다
                Text(menu.title).type(.tag, .medium).lineLimit(1).minimumScaleFactor(0.88)
            }
            .foregroundStyle(isChosen ? Tone.strong : Tone.muted)
            .frame(width: 56, height: 52)
            .background(isChosen ? Tone.chosen : .clear, in: RoundedRectangle(cornerRadius: Round.medium))
            .overlay(alignment: .topTrailing) { if menu == .turns, turns > 0 { Badge(turns, turn: true).offset(x: -4, y: 3) } }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(Deed(rawValue: menu.rawValue)?.sign ?? "")
        .accessibilityLabel(menu == .turns && turns > 0 ? say("내 차례 \(turns)개") : menu.title)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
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
        case .help: .help
        case .settings: .settings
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
        case .record: say("지난 대화")
        case .help: say("도움말")
        case .settings: say("설정")
        }
    }
}
