import AppKit
import PlopScreens
import PlopStore
import SwiftUI

/// 노치에 붙어 지금 하는 일과 내 차례를 보이는 판. 노치가 없는 화면에는 띄우지 않는다: 메뉴 막대가 같은 말을 한다.
final class Island {
    @Observable final class State {
        fileprivate(set) var islet = Islet()
        /// 노치의 크기. 판은 이것을 감싸고 양옆으로 조금 더 나온다.
        fileprivate(set) var notch = CGSize(width: 184, height: 34)
        /// 펼친 판이 자랄 수 있는 높이.
        fileprivate(set) var most: CGFloat = 560

        init() {}

        #if DEBUG
        /// 찍을 때.
        init(_ glance: Glance) { islet.see(glance, now: .now) }
        #endif
    }

    private let state = State()
    private let computers: Computers
    private let show: (Place?) -> Void
    private var panel: SlipPanel?
    private var glance = Glance()
    private var rest: Task<Void, Never>?
    private var isWide = false

    init(computers: Computers, show: @escaping (Place?) -> Void) {
        self.computers = computers
        self.show = show
    }

    func see(_ glance: Glance) {
        self.glance = glance
        look()
    }

    /// 화면을 끼우고 뺐거나, 설정에서 켜고 껐다.
    func look() {
        state.islet.see(glance, now: .now)
        rest?.cancel()
        rest = state.islet.ends.map { ends in
            Task {
                try? await Task.sleep(for: .seconds(max(0, ends.timeIntervalSinceNow) + 0.05))
                if !Task.isCancelled { look() }
            }
        }
        arrange()
    }

    private func hide() {
        state.islet.hide()
        arrange()
    }

    private func arrange() {
        guard Habit.showsIsland, state.islet.face != .none, let screen = NSScreen.screens.first(where: { $0.notch != nil }), let notch = screen.notch else { return leave() }
        let panel = panel ?? make()
        self.panel = panel
        if state.notch != notch.size { state.notch = notch.size }
        state.most = (screen.frame.height * 0.7).rounded()
        let size = isWide ? IslandView.room : CGSize(width: IslandView.closed(notch.size), height: notch.height)
        panel.setFrame(CGRect(x: notch.midX - size.width / 2, y: screen.frame.maxY - size.height, width: size.width, height: size.height), display: true)
        if !panel.isVisible { panel.orderFrontRegardless() }
    }

    /// 접힌 동안에는 판도 보이는 만큼만 둔다. 늘 떠 있는 것이 메뉴 막대와 뒤의 앱을 가리면 안 된다.
    private func stretch(_ isOpen: Bool) {
        isWide = isOpen
        if isOpen { return arrange() }
        Task {
            try? await Task.sleep(for: .milliseconds(320))
            if !isWide { arrange() }
        }
    }

    /// 접히는 모습을 다 보이고 걷는다.
    private func leave() {
        guard let panel, panel.isVisible else { return }
        Task {
            try? await Task.sleep(for: .milliseconds(300))
            if state.islet.face == .none || !Habit.showsIsland { panel.orderOut(nil) }
        }
    }

    private func make() -> SlipPanel {
        // 글쇠를 받지 않는다. 쓰던 글이 끊기지 않게 하려는 것이다
        SlipPanel(IslandView.room, takesKeys: false, level: .statusBar) {
            IslandView(state: state, computers: computers, show: show, hide: { [weak self] in self?.hide() }, stretch: { [weak self] in self?.stretch($0) })
        }
    }
}

private extension NSScreen {
    /// 카메라 자리. 없는 화면이면 nil.
    var notch: CGRect? {
        guard let left = auxiliaryTopLeftArea, let right = auxiliaryTopRightArea, safeAreaInsets.top > 0 else { return nil }
        return CGRect(x: left.maxX, y: frame.maxY - safeAreaInsets.top, width: right.minX - left.maxX, height: safeAreaInsets.top)
    }
}
