#if DEBUG
import ImageIO
import SwiftUI
import Testing
import UniformTypeIdentifiers

@testable import PlopText

/// 눈으로 보고 고칠 사진들.
@MainActor @Suite(.serialized) struct Pictures {
    private let acts = Acts(picture: { _, size in Sample.picture(size) })

    @Test(.enabled(if: Camera.folder != nil)) func pages_in_light_and_dark() async throws {
        for dark in [false, true] {
            let tone = dark ? "dark" : "light"
            for width in Camera.widths where width < 1_000 {
                let height: CGFloat = width < 500 ? 4_300 : 3_500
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
            let changes = Changes(Patch(patchText)) { _ in } picture: { _, _ in Sample.picture(.zero) }
            for width in Camera.widths { try await Camera.shoot("changes-\(Int(width))-\(tone)", changes, width: width, height: 900, dark: dark) }
            try await Camera.shoot("log-\(tone)", Log(output), width: 390, height: 420, dark: dark)
        }
    }

    /// 접힌 긴 표와 긴 코드에서 찾은 자리는 저절로 펼쳐지고, 그 줄까지 굴러가 있어야 한다.
    @Test(.enabled(if: Camera.folder != nil)) func long_tables_and_code_open_at_the_hit() async throws {
        let table = "| 책 | 지은이 | 들어온 날 | 팔린 권수 | 남은 권수 | 자리 | 덧붙임 |\n|---|---|---|---:|---:|---|---|\n"
            + (0..<120).map { "| 책 \($0) | 지은이 \($0 % 9) | 9월 \($0 % 30 + 1)일 | \($0 * 7) | \($0 % 5) | \($0 % 12)번 책장 | 손님이 다시 찾은 책이에요 |" }.joined(separator: "\n")
        let code = "```swift\n" + (0..<900).map { "let line\($0) = shelf.book(at: \($0)) // 책 \($0)권째" }.joined(separator: "\n") + "\n```"
        let wide = "| 지점 |" + (1...12).map { " \($0)월 |" }.joined() + "\n|" + String(repeating: "---|", count: 13) + "\n"
            + ["언덕길 책방", "강가 책방", "역 앞"].map { "| \($0) |" + (1...12).map { " \($0 * 1_204 + $0) |" }.joined() }.joined(separator: "\n")
        let small = "```flow\n주문 받기\n→ 상자에 담기\n  - 깨지는 것은 상자 둘에\n→ 보내기\n```\n\n![상자가 쌓인 모습](https://example.com/a.png)\n\n> [!TIP]\n> 상자는 미리 접어 두면 빨라요\n\n$$상자 = 책 / 12$$"
        for (name, text, word) in [("found-table", table, "책 97"), ("found-code", code, "line777"), ("found-wide", wide, "14460"), ("found-small", small, "상자")] {
            let writing = Writing("# 긴 것\n\n" + text + "\n\n끝이에요."), finder = Finder()
            try await Camera.shoot(name, Page(writing, finder: finder), width: Camera.widths.count > 1 ? 700 : 390, height: 640, dark: false) {
                finder.look(for: word, in: writing)
                await finder.settled()
                try? await Task.sleep(for: .milliseconds(700))
            }
        }
    }

    /// 물방울 안은 시스템 뷰가 보이지 않는 그림이다. 같은 조건인 `ImageRenderer` 로 그려도 표와 코드가 다 보여야 한다.
    @Test(.enabled(if: Camera.folder != nil)) func a_snippet_needs_no_platform_views() throws {
        let words = Writing("표와 코드\n\n| 이름 | 값 |\n|---|---:|\n| 방문 | 1,204 |\n| [가입](https://example.com) | ==91== |\n\n```sh\nmake check\n```\n\n- [x] 끝")
        let photo = ImageRenderer(content: Snippet(words).textRoom(268).padding(16).frame(width: 300).background(Look().paper).drawingGroup())
        photo.scale = 2
        let image = try #require(photo.cgImage), folder = try #require(Camera.folder)
        let file = try #require(CGImageDestinationCreateWithURL(folder.appending(path: "snippet-flat.png") as CFURL, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(file, image, nil)
        #expect(CGImageDestinationFinalize(file))
    }

    @Test(.enabled(if: Camera.folder != nil)) func big_text_and_found_words() async throws {
        try await Camera.shoot("big-390", Page(Writing(Sample.report)).textActs(acts).dynamicTypeSize(.accessibility2), width: 390, height: 3_000, dark: false)
        let writing = Writing(Sample.report), finder = Finder()
        finder.look(for: "낭독회", in: writing)
        await finder.settled()
        try await Camera.shoot("found", Page(writing, finder: finder).textActs(acts), width: Camera.widths.count > 1 ? 760 : 390, height: 1_800, dark: false)
    }
}
#endif
