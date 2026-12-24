import AppKit

/// Dock 에 놓인 그림. 앱이 밝으면 밝은 것으로, 어두우면 꾸러미에 든 것으로.
/// macOS 의 아이콘은 시스템의 밝기만 따라서, 앱의 밝기를 따로 고르면 어긋난다.
final class DockIcon {
    private var ear: NSKeyValueObservation?
    private var isLight: Bool?

    init() {
        match()
        ear = NSApp.observe(\.effectiveAppearance) { [weak self] _, _ in Task { @MainActor in self?.match() } }
    }

    /// 앱에서 고른 밝기는 창에만 걸려 있어 창에서 읽고, 창이 없으면 시스템의 것을 본다.
    func match() {
        let look = NSApp.windows.first { $0.isVisible && $0.identifier?.rawValue.hasPrefix(MacRoot.name) == true }?.effectiveAppearance ?? NSApp.effectiveAppearance
        let wish = look.bestMatch(from: [.darkAqua, .aqua]) != .darkAqua
        guard isLight != wish else { return }
        isLight = wish
        NSApp.applicationIconImage = wish ? NSImage(named: "PlopIconLight") : nil
    }
}
