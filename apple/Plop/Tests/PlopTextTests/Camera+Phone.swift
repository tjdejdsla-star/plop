#if os(iOS)
import SwiftUI
import Testing
import UIKit

@testable import PlopText

/// 시뮬레이터에서 창에 그려 사진으로 남긴다. 사진은 `PLOP_PICTURES=폴더` 를 줄 때만 찍는다.
@MainActor enum Camera {
    nonisolated static var folder: URL? { ProcessInfo.processInfo.environment["PLOP_PICTURES"].map { URL(filePath: $0) } }
    static let widths: [CGFloat] = [390]

    static func shoot(_ name: String, _ view: some View, width: CGFloat, height: CGFloat, dark: Bool, wait: Duration = .milliseconds(500), act: (() async -> Void)? = nil) async throws {
        guard let folder else { return }
        let window = try window(view, CGSize(width: width, height: height), dark: dark)
        defer { close(window) }
        try await Task.sleep(for: wait)
        await act?()
        window.layoutIfNeeded()
        try await Task.sleep(for: .milliseconds(200))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try #require(UIImage(cgImage: picture(window)).pngData()).write(to: folder.appending(path: "phone-" + name + ".png"))
    }

    static func window(_ view: some View, _ size: CGSize, dark: Bool = false) throws -> UIWindow {
        // 앱 없이 도는 시험에는 장면이 없어, 장면 없이 창을 만든다
        let window = try #require((UIWindow.self as NSObject.Type).init() as? UIWindow)
        window.frame = CGRect(origin: .zero, size: size)
        window.overrideUserInterfaceStyle = dark ? .dark : .light
        window.rootViewController = UIHostingController(rootView: view.frame(width: size.width, height: size.height).background(Look().paper).ignoresSafeArea())
        window.isHidden = false
        window.layoutIfNeeded()
        return window
    }

    static func close(_ window: UIWindow) {
        window.isHidden = true
        window.rootViewController = nil
    }

    static func picture(_ window: UIWindow) throws -> CGImage {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 3
        let image = UIGraphicsImageRenderer(bounds: window.bounds, format: format).image { context in
            if !window.drawHierarchy(in: window.bounds, afterScreenUpdates: true) { window.layer.render(in: context.cgContext) }
        }
        return try #require(image.cgImage)
    }
}
#endif
