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
        try await Task.sleep(for: wait)
        await act?()
        window.layoutIfNeeded()
        try await Task.sleep(for: .milliseconds(200))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try #require(picture(window).pngData()).write(to: folder.appending(path: "phone-" + name + ".png"))
        window.isHidden = true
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

    static func picture(_ window: UIWindow) -> UIImage {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 3
        return UIGraphicsImageRenderer(bounds: window.bounds, format: format).image { context in
            if !window.drawHierarchy(in: window.bounds, afterScreenUpdates: true) { window.layer.render(in: context.cgContext) }
        }
    }
}

/// 굴려 본다.
@MainActor struct Scrolled {
    /// 시스템은 판을 한 번 그린 뒤에는 굴려도 다시 그리지 않는다. 처음에 화면 밖이던 줄도 그려져 있어야 한다.
    @Test(arguments: ["표", "바뀐 줄"]) func rows_that_started_off_screen_are_drawn(kind: String) async throws {
        let table = "| 책 | 권수 |\n|---|---:|\n" + (0..<38).map { "| 책 \($0) | \($0 * 7) |" }.joined(separator: "\n")
        let patch = "--- a/a.txt\n+++ b/a.txt\n@@ -1,0 +1,120 @@\n" + (0..<120).map { "+책 \($0)권을 새로 들였어요" }.joined(separator: "\n") + "\n"
        let size = CGSize(width: 390, height: 500)
        let window = kind == "표" ? try Camera.window(Page(Writing(table)), size) : try Camera.window(Changes(Patch(patch)), size)
        defer { window.isHidden = true }
        try await Task.sleep(for: .milliseconds(400))
        let scroll = try #require(Self.scrolls(in: window).max { $0.contentSize.height < $1.contentSize.height })
        #expect(scroll.contentSize.height > 1_400)
        for y in [420.0, 900] {
            scroll.setContentOffset(CGPoint(x: 0, y: y), animated: false)
            try await Task.sleep(for: .milliseconds(300))
            #expect(Self.blanks(Camera.picture(window), bands: 10) == [], "\(y) 까지 굴렸을 때 빈 띠")
        }
    }

    private static func scrolls(in view: UIView) -> [UIScrollView] {
        view is UITextView ? [] : ((view as? UIScrollView).map { [$0] } ?? []) + view.subviews.flatMap(scrolls)
    }

    /// 가로 띠로 나누어, 글자가 하나도 없는 띠의 번호.
    private static func blanks(_ image: UIImage, bands: Int) -> [Int] {
        let wide = 390, tall = 500
        var bytes = [UInt8](repeating: 255, count: wide * tall)
        guard let g = CGContext(data: &bytes, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0), let picture = image.cgImage else { return [-1] }
        g.draw(picture, in: CGRect(x: 0, y: 0, width: wide, height: tall))
        let band = wide * tall / bands
        return (0..<bands).filter { i in !bytes[i * band..<(i + 1) * band].contains { $0 < 110 } }
    }
}
#endif
