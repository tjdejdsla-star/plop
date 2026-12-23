#if os(iOS)
import SwiftUI
import Testing
import UIKit

@testable import PlopText

typealias NativeWindow = UIWindow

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
        // 앱이 없으면 천천히 굴리기가 시작만 하고 나아가지 않는다
        UIView.setAnimationsEnabled(false)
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

    // MARK: 굴린 자리

    /// 글 상자도 굴리는 칸의 한 갈래라서 뺀다.
    static func scrolls(_ window: UIWindow) -> [UIScrollView] { all(UIScrollView.self, in: window).filter { !($0 is UITextView) } }

    static func top(_ window: UIWindow) -> CGFloat { scrolls(window).first?.contentOffset.y ?? -1 }

    /// 아래로 더 굴릴 수 있는 길이
    static func left(_ window: UIWindow) -> CGFloat { scrolls(window).first.map { $0.contentSize.height - $0.contentOffset.y - $0.bounds.height } ?? -1 }

    static func scroll(_ window: UIWindow, to y: CGFloat) { scrolls(window).first?.setContentOffset(CGPoint(x: 0, y: y), animated: false) }

    static func settle(_ window: UIWindow) { window.layoutIfNeeded() }

    /// `spot` 이 온전히 보이면, 그것을 담은 가장 안쪽 굴리는 칸의 왼쪽 위에서 잰 자리.
    static func seen(_ spot: CGRect, of view: UIView) -> CGPoint? {
        guard let window = view.window else { return nil }
        let place = view.convert(spot, to: window), around = sequence(first: view, next: \.superview).compactMap { $0 as? UIScrollView }.filter { !($0 is UITextView) }
        let shown = around.reduce(window.bounds) { $0.intersection($1.convert($1.bounds, to: window)) }
        guard shown.insetBy(dx: -0.5, dy: -0.5).contains(place), let inner = around.first else { return nil }
        let corner = inner.convert(inner.bounds.origin, to: window)
        return CGPoint(x: place.minX - corner.x, y: place.minY - corner.y)
    }

    static func all<V: UIView>(_ kind: V.Type, in view: UIView) -> [V] {
        ((view as? V).map { [$0] } ?? []) + view.subviews.flatMap { all(kind, in: $0) }
    }
}
#endif
