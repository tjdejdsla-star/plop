#if os(macOS)
import AppKit
import SwiftUI
import Testing

@testable import PlopText

/// 화면에 띄우지 않은 창에 그려 사진으로 남긴다. 사진은 `PLOP_PICTURES=폴더` 를 줄 때만 찍는다.
@MainActor enum Camera {
    nonisolated static var folder: URL? { ProcessInfo.processInfo.environment["PLOP_PICTURES"].map { URL(filePath: $0) } }
    /// 찍어 볼 폭
    static let widths: [CGFloat] = [390, 760, 1_000]

    static func shoot(_ name: String, _ view: some View, width: CGFloat, height: CGFloat, dark: Bool, wait: Duration = .milliseconds(350), act: (() async -> Void)? = nil) async throws {
        guard let folder else { return }
        let window = NSWindow(contentRect: CGRect(x: -30_000, y: -30_000, width: width, height: height), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        let paper = Look().paper
        let host = NSHostingView(rootView: view.frame(width: width, height: height).background(paper).environment(\.colorScheme, dark ? .dark : .light))
        host.frame = CGRect(x: 0, y: 0, width: width, height: height)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        try await Task.sleep(for: wait)
        await act?()
        host.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(120))
        let rep = try #require(NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(width * 2), pixelsHigh: Int(height * 2), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
        rep.size = CGSize(width: width, height: height)
        host.cacheDisplay(in: host.bounds, to: rep)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try #require(rep.representation(using: .png, properties: [:])).write(to: folder.appending(path: name + ".png"))
        window.contentView = nil
        window.close()
    }
}
#endif
