#if os(macOS)
import AppKit
import SwiftUI
import Testing

@testable import PlopText

/// 화면에 띄우지 않은 창에 그려 사진으로 남긴다. 사진은 `PLOP_PICTURES=폴더` 를 줄 때만 찍는다.
@MainActor enum Camera {
    nonisolated static var folder: URL? { ProcessInfo.processInfo.environment["PLOP_PICTURES"].map { URL(filePath: $0) } }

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

@MainActor @Suite(.serialized) struct Pictures {
    private let acts = Acts(picture: { _, size in Sample.picture(size) })

    @Test(.enabled(if: Camera.folder != nil)) func pages_in_light_and_dark() async throws {
        for dark in [false, true] {
            let tone = dark ? "dark" : "light"
            for (width, height) in [(390.0, 4_300.0), (760.0, 3_500.0)] {
                try await Camera.shoot("page-\(Int(width))-\(tone)", Page(Writing(Sample.report)).textActs(acts), width: width, height: height, dark: dark)
                try await Camera.shoot("extra-\(Int(width))-\(tone)", Page(Writing(Sample.extra)).textActs(acts), width: width, height: height, dark: dark)
            }
        }
    }

    @Test(.enabled(if: Camera.folder != nil)) func snippets_changes_and_logs() async throws {
        let short = Writing("## 다 했어요\n표를 **두 장**으로 나눴어요. `요약` 은 첫 장에 있고, 자세한 것은 [둘째 장](https://example.com)에 있어요.\n\n1. 겹치는 줄을 뺐어요\n2. 합계를 다시 셌어요\n   - 지난달 것도 함께\n- [x] 확인함\n\n| 항목 | 값 |\n|---|---:|\n| 방문 | 1,204 |\n| 가입 | 91 |\n\n```sh\nmake check\n```\n\n끝이에요.")
        let output = Output("\u{1B}[90m12:00:01\u{1B}[0m 자료를 읽어요\n받는 중 10%\r받는 중 100%\n\u{1B}[32m됨\u{1B}[0m 3개를 바꿨어요\n\u{1B}[31;1m오류\u{1B}[0m 파일이 없어요: \u{1B}[36mshelf.txt\u{1B}[0m\n" + (1...60).map { "\u{1B}[90m\($0)\u{1B}[0m 책을 꽂았어요 shelf/\($0 % 7)" }.joined(separator: "\n"))
        await output.settled()
        for dark in [false, true] {
            let tone = dark ? "dark" : "light"
            let bubbles = VStack(alignment: .leading, spacing: 20) {
                Snippet(short).padding(16).background(Color.grey(0.93, 0.2), in: .rect(cornerRadius: 20)).frame(maxWidth: 300, alignment: .leading)
                Snippet(short, lines: 5).padding(16).background(Color.grey(0.93, 0.2), in: .rect(cornerRadius: 20)).frame(maxWidth: 300, alignment: .leading)
                Snippet(Writing("네, 됐어요."), lines: 5).padding(16).background(Color.grey(0.93, 0.2), in: .rect(cornerRadius: 20))
            }.padding(16).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            try await Camera.shoot("snippet-\(tone)", bubbles.textActs(acts), width: 390, height: 900, dark: dark)
            let changes = Changes(Patch(patchText), picture: { _, _ in Sample.picture(.zero) }) { _ in }
            try await Camera.shoot("changes-390-\(tone)", changes, width: 390, height: 900, dark: dark)
            try await Camera.shoot("changes-1000-\(tone)", changes, width: 1000, height: 800, dark: dark)
            try await Camera.shoot("changes-760-\(tone)", changes, width: 760, height: 800, dark: dark)
            try await Camera.shoot("log-\(tone)", Log(output), width: 560, height: 420, dark: dark)
        }
    }

    @Test(.enabled(if: Camera.folder != nil)) func big_text_and_found_words() async throws {
        try await Camera.shoot("big-390", Page(Writing(Sample.report)).textActs(acts).dynamicTypeSize(.accessibility2), width: 390, height: 3_000, dark: false)
        let writing = Writing(Sample.report), finder = Finder()
        finder.look(for: "낭독회", in: writing)
        await finder.settled()
        try await Camera.shoot("found", Page(writing, finder: finder).textActs(acts), width: 760, height: 1_800, dark: false)
    }
}
#endif
