import Foundation
import Testing
@testable import PlopData

/// 답과 결과에서 먼저 보일 것을 고르는 규칙.
@Suite struct AnswerTests {
    @Test func a_made_file_comes_before_the_pictures_beside_it() throws {
        let finish = try #require(Finish([
            "job": 20, "show": [["kind": "image", "url": "/done/20/show/0", "name": "바다.jpg"]],
            "files": [["name": "일정.md", "kind": "글", "url": "/jobs/20/file"], ["name": "바다.jpg", "kind": "그림"]],
        ]))
        #expect(finish.lead?.media?.path == "/jobs/20/file")
    }

    @Test func without_a_file_to_open_the_first_picture_leads() throws {
        let finish = try #require(Finish([
            "job": 16, "show": [["kind": "video", "url": "/jobs/16/file", "name": "바다.mov"]], "files": [["name": "바다.mov", "kind": "영상"]],
        ]))
        #expect(finish.lead?.media?.path == "/jobs/16/file")
        #expect(try #require(Finish(["job": 3])).lead == nil)
    }

    @Test func a_job_without_a_result_tells_why_it_stopped_or_what_it_is_doing() throws {
        let stopped = try #require(JobPage(["id": 8, "title": "문자 보내기", "status": "failed", "error": "연결되지 않았어요"]))
        #expect(stopped.words == "연결되지 않았어요")
        let going = try #require(JobPage(["id": 9, "title": "표 만들기", "status": "running", "now": "표를 채우는 중"]))
        #expect(going.words == "표를 채우는 중")
        let done = try #require(JobPage(["id": 3, "title": "정리", "status": "done", "result_text": "다 했어요"]))
        #expect(done.words == "다 했어요")
    }

    @Test func the_memory_lines_at_the_end_are_taken_out_of_the_answer() {
        let (words, notes) = MemoryNote.split("그렇게 할게요.\n\n기억해 둘게요: 회의는 화요일\n(아니면 \"방금 거 잊어 줘\")")
        #expect(words == "그렇게 할게요." && notes == [MemoryNote("회의는 화요일")])
        let project = MemoryNote.split("‘소식지’ 기억에 적어 둘게요: 표지는 파랑")
        #expect(project.words.isEmpty && project.notes == [MemoryNote("표지는 파랑", project: "소식지")])
        #expect(MemoryNote.split("기억해 둘까요: 짧은 글이 좋다").notes.first?.isAsking == true)
        #expect(MemoryNote.split("기억해 둘 만한 말이에요").notes.isEmpty)
    }

    @Test func only_an_answer_gives_up_its_memory_lines() throws {
        let words = "네.\n기억해 둘까요: 짧은 글이 좋다"
        let answer = try #require(Talk(["id": 2, "role": "plop", "text": .string(words), "done": true]))
        #expect(answer.told.words == "네." && answer.told.notes == [MemoryNote("짧은 글이 좋다", isAsking: true)])
        let mine = try #require(Talk(["id": 1, "role": "me", "text": .string(words)]))
        #expect(mine.told.words == words && mine.told.notes.isEmpty)
    }

    @Test func a_note_that_something_was_allowed_says_what() {
        #expect(Allowed.what("자동 허용: git push") == "git push")
        #expect(Allowed.what("허용 : 폴더 읽기") == "폴더 읽기")
        #expect(Allowed.what("허용할지 물었어요") == nil)
    }

    @Test func the_time_between_words_is_padded_only_in_past_talks() throws {
        let at = try #require(Calendar.current.date(bySettingHour: 9, minute: 5, second: 0, of: .now))
        #expect(Moment.mark(at).hasSuffix(" 9:05"))
        #expect(Moment.mark(at, isPadded: true).hasSuffix(" 09:05"))
    }
}
