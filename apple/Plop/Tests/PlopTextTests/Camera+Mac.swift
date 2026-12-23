#if os(macOS)
import AppKit
import SwiftUI
import Testing

@testable import PlopText

typealias NativeWindow = NSWindow

/// 화면에 띄우지 않은 창에 그려 사진으로 남긴다. 사진은 `PLOP_PICTURES=폴더` 를 줄 때만 찍는다.
@MainActor enum Camera {
    nonisolated static var folder: URL? { ProcessInfo.processInfo.environment["PLOP_PICTURES"].map { URL(filePath: $0) } }
    /// 찍어 볼 폭
    static let widths: [CGFloat] = [390, 760, 1_000]

    static func shoot(_ name: String, _ view: some View, width: CGFloat, height: CGFloat, dark: Bool, wait: Duration = .milliseconds(350), act: (() async -> Void)? = nil) async throws {
        guard let folder else { return }
        let window = try window(view, CGSize(width: width, height: height), dark: dark)
        defer { close(window) }
        try await Task.sleep(for: wait)
        await act?()
        window.contentView?.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(120))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try #require(NSBitmapImageRep(cgImage: picture(window)).representation(using: .png, properties: [:])).write(to: folder.appending(path: name + ".png"))
    }

    static func window(_ view: some View, _ size: CGSize, dark: Bool = false) throws -> NSWindow {
        let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: -30_000, y: -30_000), size: size), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        let host = NSHostingView(rootView: view.frame(width: size.width, height: size.height).background(Look().paper).environment(\.colorScheme, dark ? .dark : .light))
        host.frame = CGRect(origin: .zero, size: size)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        return window
    }

    static func close(_ window: NSWindow) {
        window.contentView = nil
        window.close()
    }

    static func picture(_ window: NSWindow) throws -> CGImage {
        let host = try #require(window.contentView), size = host.bounds.size
        let rep = try #require(NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size.width * 2), pixelsHigh: Int(size.height * 2), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
        rep.size = size
        host.cacheDisplay(in: host.bounds, to: rep)
        return try #require(rep.cgImage)
    }

    // MARK: 굴린 자리

    private static func page(_ window: NSWindow) -> NSScrollView? { window.contentView.flatMap { all(NSScrollView.self, in: $0).first } }

    static func top(_ window: NSWindow) -> CGFloat { page(window)?.contentView.bounds.minY ?? -1 }

    /// 아래로 더 굴릴 수 있는 길이
    static func left(_ window: NSWindow) -> CGFloat { page(window).map { ($0.documentView?.frame.height ?? 0) - $0.contentView.bounds.maxY } ?? -1 }

    static func scroll(_ window: NSWindow, to y: CGFloat) {
        guard let page = page(window) else { return }
        page.contentView.scroll(to: CGPoint(x: 0, y: y))
        page.reflectScrolledClipView(page.contentView)
    }

    static func settle(_ window: NSWindow) { window.contentView?.layoutSubtreeIfNeeded() }

    /// `spot` 이 온전히 보이면, 그것을 담은 가장 안쪽 굴리는 칸의 왼쪽 위에서 잰 자리.
    static func seen(_ spot: CGRect, of view: NSView) -> CGPoint? {
        guard view.visibleRect.contains(spot), let clip = view.enclosingScrollView?.contentView else { return nil }
        let place = view.convert(spot, to: clip)
        return CGPoint(x: place.minX - clip.bounds.minX, y: place.minY - clip.bounds.minY)
    }

    static func all<V: NSView>(_ kind: V.Type, in window: NSWindow) -> [V] { window.contentView.map { all(kind, in: $0) } ?? [] }

    private static func all<V: NSView>(_ kind: V.Type, in view: NSView) -> [V] {
        ((view as? V).map { [$0] } ?? []) + view.subviews.flatMap { all(kind, in: $0) }
    }
}
#endif
