import Foundation
@testable import PlopStore
import Testing

/// 앱이 떠 둔 첫 모습을 기기에 남기는 곳.
struct DrawnTests {
    private let folder = URL.temporaryDirectory.appending(path: "plop-drawn-\(UUID().uuidString)")

    @Test func 남긴_것을_다시_찾고_치우면_없다() async {
        let drawn = Drawn(folder)
        #expect(await drawn.find("web:600x448:/jobs/9/file") == nil)
        await drawn.keep(Data([1, 2, 3]), for: "web:600x448:/jobs/9/file")
        let found = await Drawn(folder).find("web:600x448:/jobs/9/file")
        #expect(found?.data == Data([1, 2, 3]))
        #expect(found?.isOld == false)
        #expect(await drawn.find("web:640x224:/jobs/9/file") == nil)
        drawn.erase()
        #expect(await drawn.find("web:600x448:/jobs/9/file") == nil)
    }

    @Test func 오래된_것은_보여_주되_새로_뜨라고_한다() async throws {
        let drawn = Drawn(folder)
        await drawn.keep(Data([7]), for: "가")
        let file = try #require(try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil).first)
        #expect(!file.lastPathComponent.contains("가"))
        try FileManager.default.setAttributes([.modificationDate: Date.now.addingTimeInterval(-7200)], ofItemAtPath: file.path)
        #expect(await drawn.find("가")?.isOld == true)
        drawn.erase()
    }

    @Test func 자리를_주지_않으면_남기지_않는다() async {
        let drawn = Drawn(nil)
        await drawn.keep(Data([1]), for: "가")
        #expect(await drawn.find("가") == nil)
    }
}
