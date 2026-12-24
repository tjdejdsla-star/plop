import PlopData
import Testing
@testable import PlopScreens

@MainActor @Suite struct JobNotesTests {
    private func notes(_ words: [String]) throws -> JobNotes? {
        JobNotes(try #require(JobPage(["id": 11, "title": "화면 새로 짜기", "status": "running", "notes": .array(words.map { ["t": .string($0)] })])))
    }

    @Test func a_single_note_is_not_gathered_again() throws {
        #expect(try notes([]) == nil)
        #expect(try notes(["뼈대를 잡았어요"]) == nil)
        #expect(try notes(["뼈대를 잡았어요", "합계를 붙였어요"])?.count == 2)
    }

    @Test func allowed_ones_in_a_row_count_as_one_line() throws {
        #expect(try notes(["뼈대를 잡았어요", "자동 허용: 시험 돌리기", "자동 허용: 파일 고치기", "합계를 붙였어요"])?.count == 3)
    }

    @Test func only_the_last_twelve_are_kept() throws {
        #expect(try notes((1...20).map { "걸음 \($0)" })?.count == 12)
    }
}
