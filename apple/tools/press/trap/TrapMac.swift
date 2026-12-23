import SwiftUI

@main enum TrapMac {
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        let window = TrapWindow(contentRect: CGRect(x: 0, y: 0, width: 700, height: 760), styleMask: .borderless, backing: .buffered, defer: false)
        window.contentView = TrapHost(rootView: TrapView().frame(width: 700, height: 760))
        window.level = NSWindow.Level(Int(CGWindowLevelForKey(.minimumWindow)) + 1)
        window.collectionBehavior = [.stationary, .ignoresCycle, .canJoinAllSpaces]
        window.ignoresMouseEvents = true
        window.isReleasedWhenClosed = false
        window.setFrameOrigin(.zero)
        window.orderFrontRegardless()
        print("window \(window.windowNumber)")
        fflush(stdout)
        app.run()
    }
}

private final class TrapHost<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

private final class TrapWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
    override var occlusionState: NSWindow.OcclusionState { isVisible ? .visible : [] }
    override func constrainFrameRect(_ frame: NSRect, to screen: NSScreen?) -> NSRect { frame }
}
