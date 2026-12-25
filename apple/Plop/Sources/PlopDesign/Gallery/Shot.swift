#if DEBUG
import SwiftUI

/// 사진 찍기. `tools/shot.sh` 가 실행 인자로 무엇을 어떤 모습으로 찍을지 알린다.
/// 앱은 켜질 때 `Shot.current` 를 보고, 있으면 그 이름의 화면만 보기 자료로 띄운다.
public struct Shot {
    /// `-shot 이름`
    public let name: String
    /// `-look dark`
    public let dark: Bool
    /// `-text accessibility1` 처럼 `DynamicTypeSize` 의 이름.
    public let text: DynamicTypeSize
    /// `-size 1180x800`. Mac 창의 크기.
    public let size: CGSize
    /// `-low YES`. 긴 화면을 맨 아래까지 내린 모습.
    public let isLow: Bool

    /// 사진 찍기로 켜졌을 때만 있다.
    public static var current: Shot? {
        let given = UserDefaults.standard
        guard let name = given.string(forKey: "shot") else { return nil }
        let sides = (given.string(forKey: "size") ?? "").split(separator: "x").compactMap { Double($0) }
        let text = given.string(forKey: "text") ?? "large"
        return Shot(
            name: name,
            dark: given.string(forKey: "look") == "dark",
            text: DynamicTypeSize.allCases.first { String(describing: $0) == text } ?? .large,
            size: sides.count == 2 ? CGSize(width: sides[0], height: sides[1]) : CGSize(width: 1180, height: 800),
            isLow: given.bool(forKey: "low")
        )
    }
}

public extension View {
    /// 찍을 모습으로 맞춘다. 사진 찍기가 아니면 아무것도 하지 않는다.
    @ViewBuilder func shotLook(_ shot: Shot? = .current) -> some View {
        if let shot {
            environment(\.dynamicTypeSize, shot.text)
                .preferredColorScheme(shot.dark ? .dark : .light)
                .defaultScrollAnchor(shot.isLow ? .bottom : nil)
        } else {
            self
        }
    }
}

#if os(macOS)
public extension Shot {
    /// 보이지 않는 자리에 창을 하나 띄우고 창 번호를 적은 뒤 기다린다. 초점을 가져가지 않고 독에도 나오지 않는다.
    /// `if let shot = Shot.current { shot.run { Root(sample) } } else { PlopMac.main() }`
    /// 큰 창은 framed 로 띄워 닫기·최소화·확대 단추까지 진짜 자리에 있는 모습으로 찍는다.
    func run<Content: View>(framed: Bool = false, @ViewBuilder _ content: () -> Content) {
        let app = NSApplication.shared
        let lively = UserDefaults.standard.double(forKey: "lively")
        // 앞에 나설 수 없는 앱에는 화면이 그릴 종이를 돌려주지 않아 물방울이 세 장 만에 멎는다. 물이 도는 것을 볼 때만 푼다
        app.setActivationPolicy(lively > 0 ? .accessory : .prohibited)
        let window = ShotWindow(
            contentRect: CGRect(origin: .zero, size: size),
            styleMask: framed ? [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView] : .borderless,
            backing: .buffered, defer: false
        )
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        window.backgroundColor = .clear
        window.isOpaque = false
        window.isReleasedWhenClosed = false
        let host = ShotHost(
            rootView: content().shotLook(self).environment(\.appearsActive, window.front)
                .frame(width: framed ? nil : size.width, height: framed ? nil : size.height)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        )
        // 제목 막대가 있는 창은 진짜 창처럼 창의 크기를 따른다
        if framed { host.sizingOptions = [] }
        window.contentView = host
        // 배경 그림보다도 뒤에 깐다. 사람 눈에는 보이지 않지만 화면 서버는 그대로 그린다
        window.level = NSWindow.Level(Int(CGWindowLevelForKey(.minimumWindow)) + 1)
        window.collectionBehavior = [.stationary, .ignoresCycle, .canJoinAllSpaces]
        window.ignoresMouseEvents = true
        // 제목 막대까지 넣은 창 전체가 적힌 크기다
        window.setFrame(CGRect(origin: .zero, size: size), display: false)
        window.live(for: lively)
        window.orderFrontRegardless()
        print("window \(window.windowNumber)")
        fflush(stdout)
        app.run()
    }
}

/// 앞에 나서지 않는 앱에서는 첫 누름이 창을 앞으로 부르는 데 쓰이고 버려진다. 스스로 눌러 살필 때 그러지 않게 한다.
private final class ShotHost<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

/// 앞에 나서지 않고 배경 그림에 가려져 있어도, 쓰고 있는 창처럼 움직이고 그린다. `-front NO` 면 뒤에 물러난 창처럼 그린다.
private final class ShotWindow: NSWindow {
    let front = UserDefaults.standard.string(forKey: "front") != "NO"
    private var isLive = false { didSet { NotificationCenter.default.post(name: NSWindow.didChangeOcclusionStateNotification, object: self) } }
    /// 배경 그림에 다 가려진 창에서는 화면의 박자로 도는 그림(물방울)이 돌지 않는다.
    /// 적힌 초만큼은 앞에 두되 속을 눈에 보이지 않게 비우고, 찍기 전에 도로 채워 배경 그림 뒤로 깐다.
    func live(for seconds: Double) {
        guard seconds > 0 else { return }
        let under = level
        level = .statusBar
        contentView?.alphaValue = 0.004
        Task {
            // 창이 화면에 오른 뒤에 켠다
            try? await Task.sleep(for: .milliseconds(300))
            isLive = true
            try? await Task.sleep(for: .seconds(seconds))
            isLive = false
            level = under
            contentView?.alphaValue = 1
        }
    }
    override var canBecomeKey: Bool { true }
    override var isKeyWindow: Bool { front }
    override var isMainWindow: Bool { front }
    /// 유리는 이것을 물어 앞에 있는 창인지 안다. 알리는 공개된 길이 없다. 배포하는 앱에는 들어가지 않는다.
    @objc(_hasActiveAppearance) func looksActive() -> Bool { front }
    override var occlusionState: NSWindow.OcclusionState { isLive || isVisible ? .visible : [] }
    override func constrainFrameRect(_ frame: NSRect, to screen: NSScreen?) -> NSRect { frame }
}
#endif
#endif
