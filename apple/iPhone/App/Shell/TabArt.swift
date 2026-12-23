import PlopDesign
import PlopScreens
import SwiftUI

/// 아래 탭의 그림. 시스템의 탭은 그림 파일만 받으므로 앱의 그림을 한 번 구워 둔다. plop 의 여섯 방울은 누르면 한 바퀴 돈다.
@Observable final class TabArt {
    private static let frames = 28

    /// 지금 보일 장. 0 은 멈춘 모습.
    private(set) var frame = 0
    @ObservationIgnored private var pictures: [String: UIImage] = [:]
    @ObservationIgnored private var turning: Task<Void, Never>?

    init() {
        // 내 차례는 어디서나 개나리색이다
        let look = UITabBarAppearance()
        for line in [look.stackedLayoutAppearance, look.inlineLayoutAppearance, look.compactInlineLayoutAppearance] {
            for state in [line.normal, line.selected] {
                state.badgeBackgroundColor = UIColor(Tone.turnFill)
                state.badgeTextAttributes = [.foregroundColor: UIColor(Tone.turnInk)]
            }
        }
        // 아이패드의 위쪽 탭은 이 값을 본다
        UITabBarItem.appearance().badgeColor = UIColor(Tone.turnFill)
        UITabBar.appearance().standardAppearance = look
        UITabBar.appearance().scrollEdgeAppearance = look
    }

    func spin() {
        turning?.cancel()
        turning = Task {
            for step in 1..<Self.frames {
                frame = step
                try? await Task.sleep(for: .milliseconds(32))
                if Task.isCancelled { return }
            }
            frame = 0
        }
    }

    func picture(_ icon: Icon, isChosen: Bool, frame: Int = 0) -> UIImage {
        let key = "\(icon.rawValue)-\(isChosen)-\(frame)"
        if let made = pictures[key] { return made }
        // 처음과 끝이 느리고 가운데가 빠르다
        let part = Double(frame) / Double(Self.frames), turned = part * part * (3 - 2 * part)
        let glyph = Glyph(icon, 23, isChosen ? .semibold : .medium, filled: isChosen)
            .rotationEffect(.degrees(turned * 360))
            .frame(width: 30, height: 30)
            .environment(\.dynamicTypeSize, .large)
        let renderer = ImageRenderer(content: glyph)
        renderer.scale = 3
        let made = (renderer.uiImage ?? UIImage()).withRenderingMode(.alwaysTemplate)
        pictures[key] = made
        return made
    }
}

struct TabFace: View {
    let tab: Paths.Tab
    let isChosen: Bool
    let art: TabArt

    var body: some View {
        Image(uiImage: art.picture(tab.icon, isChosen: isChosen, frame: tab == .home ? art.frame : 0)).accessibilityLabel(tab.name)
    }
}
