import PlopDesign
import PlopScreens
import SwiftUI

/// 하던 일 위에 뜨는 창: 찾기, 새 프로젝트, 단축키, 설정. 바깥을 누르거나 esc 로 닫힌다.
struct OverWindow: View {
    let studio: Studio
    let over: Studio.Over

    var body: some View {
        GeometryReader { space in
            ZStack {
                Color.black.opacity(isSettings ? 0.28 : 0.33)
                    .contentShape(Rectangle())
                    .onTapGesture(perform: close)
                    .accessibilityLabel(say("닫기"))
                    .accessibilityAddTraits(.isButton)
                switch over {
                case .find:
                    SearchPanel(close: close)
                        .frame(width: min(622, max(275, space.size.width - 44)), height: min(520, space.size.height * 0.72))
                        .overSheet(20)
                        .padding(.top, max(28, space.size.height * 0.14))
                        .frame(maxHeight: .infinity, alignment: .top)
                case .keys:
                    KeysSheet(close: close)
                        .frame(width: min(495, max(275, space.size.width - 44)))
                        .frame(maxHeight: max(268, space.size.height - 56))
                        .fixedSize(horizontal: false, vertical: true)
                        .overSheet(20)
                case .project:
                    ProjectMaker { name in
                        close()
                        if let name { studio.go(.room(name)) }
                    }
                    .frame(width: min(495, max(275, space.size.width - 44)))
                case .settings(let place):
                    SettingsSheet(studio: studio, place: place)
                        .frame(width: min(912, space.size.width - 48), height: min(666, space.size.height - 64))
                        .overSheet(16)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .background { Button("", action: close).keyboardShortcut(.cancelAction).opacity(0).accessibilityHidden(true) }
    }

    private var isSettings: Bool { if case .settings = over { true } else { false } }
    private func close() { studio.over = nil }
}

/// 설정과 도움말, 휴지통. 안에서 고른 쪽도 이 창에서 열리고, 그 밖의 화면으로 가면 창이 닫힌다.
private struct SettingsSheet: View {
    let studio: Studio
    let place: Place

    var body: some View {
        PlaceView(place)
            .id(face)
            .environment(\.ground, Tone.page)
            .environment(\.leave, Leave { studio.over = nil })
            .environment(\.go, Go { studio.go($0) })
    }

    /// 설정은 쪽을 바꿔도 왼쪽 목록과 찾던 말이 남는다.
    private var face: AnyHashable { if case .settings = place { "settings" } else { place } }
}

private extension View {
    /// 떠 있는 창의 판.
    func overSheet(_ radius: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(Tone.page)
            .clipShape(shape)
            .overlay { shape.strokeBorder(Tone.edge, lineWidth: 0.5).allowsHitTesting(false) }
            .shadow(color: .black.opacity(0.18), radius: 28, y: 10)
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
    }
}
