// 창에 보이는 것을 접근성 나무로 읽는다. VoiceOver 가 읽는 바로 그것이라, 이름 없는 단추도 여기서 드러난다.
import AppKit

/// SwiftUI 의 나무 마디는 이 이름의 것들에 답하지만 NSAccessibilityProtocol 이라고 말하지는 않는다. 그래서 물어보고 쓴다.
@objc protocol Spoken {
    @objc optional func accessibilityRole() -> String?
    @objc optional func accessibilitySubrole() -> String?
    @objc optional func accessibilityLabel() -> Any?
    @objc optional func accessibilityTitle() -> Any?
    @objc optional func accessibilityValue() -> Any?
    @objc optional func accessibilityHelp() -> Any?
    @objc optional func accessibilityPlaceholderValue() -> Any?
    @objc optional func accessibilityChildren() -> [Any]?
    @objc optional func accessibilityFrame() -> NSRect
    @objc optional func isAccessibilityEnabled() -> Bool
    @objc optional func isAccessibilitySelected() -> Bool
    @objc optional func isAccessibilityFocused() -> Bool
    @objc optional func accessibilityCustomActions() -> [NSAccessibilityCustomAction]?
    @objc optional func isAccessibilitySelectorAllowed(_ selector: Selector) -> Bool
    @objc optional func accessibilityPerformPress() -> Bool
    @objc optional func accessibilityHitTest(_ point: NSPoint) -> Any?
}

func spoken(_ thing: Any) -> Spoken { unsafeBitCast(thing as AnyObject, to: Spoken.self) }

/// 글 하나가 꾸민 글(NSAttributedString)로 올 때가 있다. 글이라고 믿고 받으면 앱이 엉뚱한 곳에서 꺼진다.
func plain(_ words: Any??) -> String {
    switch words ?? nil {
    case let words as String: words
    case let words as NSAttributedString: words.string
    case let other?: "\(other)"
    case nil: ""
    }
}

/// 한 번 읽은 나무.
struct Tree {
    var nodes: [[String: Any]] = []
    /// 마디마다 그 물건. 접근성으로 누를 때 쓴다.
    var things: [AnyObject] = []
    var scrolls: [NSScrollView] = []
    /// 글과 자리를 이은 것. 화면이 멈췄는지 견준다.
    var trace = Hasher()
    private var window = NSWindow()

    static func read() -> Tree {
        var tree = Tree()
        for (index, window) in Self.windows.enumerated() {
            guard let view = window.contentView else { continue }
            tree.window = window
            tree.walk(view, up: -1, window: index, scroll: -1, clip: CGRect(origin: .zero, size: window.frame.size), depth: 0)
        }
        return tree
    }

    /// 보이는 창들. 맨 앞이 앱의 창이고 그 뒤는 창에서 뜬 작은 창들이다.
    static var windows: [NSWindow] {
        NSApp.windows.filter { $0.isVisible && $0.contentView != nil && !$0.className.contains("StatusBar") }.sorted { $0.windowNumber < $1.windowNumber }
    }

    private mutating func walk(_ thing: Any, up: Int, window at: Int, scroll: Int, clip: CGRect, depth: Int) {
        guard depth < 60, nodes.count < 4000 else { return }
        let it = spoken(thing)
        let role = it.accessibilityRole?() ?? ""
        guard role != "AXScrollBar" else { return }
        let box = place(it.accessibilityFrame?() ?? .zero)
        let here = nodes.count
        let press = it.isAccessibilitySelectorAllowed?(#selector(Spoken.accessibilityPerformPress)) ?? false
        let menu = it.isAccessibilitySelectorAllowed?(#selector(NSAccessibilityProtocol.accessibilityPerformShowMenu)) ?? false
        let isView = thing is NSView
        var node: [String: Any] = [
            "r": role, "s": it.accessibilitySubrole?() ?? "", "l": plain(it.accessibilityLabel?()), "t": plain(it.accessibilityTitle?()),
            "v": plain(it.accessibilityValue?()), "h": plain(it.accessibilityHelp?()),
            "p": plain(it.accessibilityPlaceholderValue?()), "f": [box.minX, box.minY, box.width, box.height].map { Double($0) },
            "e": it.isAccessibilityEnabled?() ?? true, "c": it.isAccessibilitySelected?() ?? false, "o": it.isAccessibilityFocused?() ?? false,
            "a": (press && !isView ? ["press"] : []) + (menu && !isView ? ["menu"] : []),
            "x": (it.accessibilityCustomActions?() ?? nil)?.map(\.name) ?? [],
            "i": here, "u": up, "w": at, "z": scroll, "d": depth,
            "y": clip.insetBy(dx: -1, dy: -1).contains(CGPoint(x: box.midX, y: box.midY)),
        ]
        var (scroll, clip) = (scroll, clip)
        if let view = thing as? NSScrollView {
            scroll = scrolls.count
            scrolls.append(view)
            clip = clip.intersection(box)
            let (seen, whole) = (view.contentView.bounds, view.documentView?.frame.size ?? .zero)
            node["g"] = [seen.minY, whole.height, seen.height, seen.minX, whole.width, seen.width].map { Double($0) }
        }
        for part in ["r", "l", "v"] { trace.combine(node[part] as? String) }
        trace.combine(Int(box.midX)); trace.combine(Int(box.midY)); trace.combine(node["e"] as? Bool); trace.combine(node["c"] as? Bool)
        nodes.append(node)
        things.append(thing as AnyObject)
        for child in (it.accessibilityChildren?() ?? nil) ?? [] {
            walk(child, up: here, window: at, scroll: scroll, clip: clip, depth: depth + 1)
        }
    }

    /// 화면의 자리(왼쪽 아래에서 잼)를 창의 자리(왼쪽 위에서 잼)로.
    private func place(_ box: CGRect) -> CGRect {
        // 아직 놓이지 않은 조각은 끝없는 자리를 말한다. 수로 적으려 하면 앱이 꺼지니 없는 자리로 본다
        guard [box.minX, box.minY, box.maxX, box.maxY].allSatisfy({ abs($0) < 1e6 }) else { return .zero }
        return CGRect(x: box.minX - window.frame.minX, y: window.frame.maxY - box.maxY, width: box.width, height: box.height)
    }
}
