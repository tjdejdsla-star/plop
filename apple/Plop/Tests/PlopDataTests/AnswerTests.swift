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

    @Test func a_step_opens_to_what_it_was_given_and_how_it_went() throws {
        let page = try #require(JobPage([
            "id": 11, "title": "화면 새로 짜기", "status": "running",
            "step_details": [
                ["index": 0, "summary": "셋을 골랐어요", "body": "여섯 곳을 견준다", "substeps": [["t": "여섯 곳을 견준다", "s": "d"]], "notes": []],
                ["index": 1, "now": "합계를 붙이는 중", "error": "", "notes": [["at": 1_792_039_200, "t": "뼈대를 잡았어요", "step": 1]]],
                ["summary": "몇째인지 모르는 것"],
            ],
        ]))
        #expect(page.logs.map(\.id) == [0, 1])
        #expect(page.logs[0].summary == "셋을 골랐어요" && page.logs[0].body == "여섯 곳을 견준다" && page.logs[0].inner.first?.state == .done)
        #expect(page.logs[1].now == "합계를 붙이는 중" && page.logs[1].error == nil && page.logs[1].notes.map(\.text) == ["뼈대를 잡았어요"])
    }

    @Test func what_cannot_be_taken_back_asks_first() throws {
        let undo = try #require(Next(["id": "site_undo", "label": "되돌리기", "do": "post", "url": "/site/2/undo", "ask": "모두 원래대로 돌릴까요?"]))
        #expect(undo.asks == "모두 원래대로 돌릴까요?")
        #expect(try #require(Next(["id": "more", "label": "더 찾기", "do": "follow", "text": "더 찾아 줘"])).asks == nil)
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
        #expect(Allowed.what("자동 허용: 앱 위치를 읽으려고 · ls -al") == "앱 위치를 읽으려고")
        #expect(Allowed.what("자동 허용: git push") == "명령 하나")
        #expect(Allowed.what("허용 : 폴더 읽기") == "폴더 읽기")
        #expect(Allowed.what("허용할지 물었어요") == nil)
    }

    @Test func what_was_allowed_stays_among_the_notes_of_a_step() throws {
        let page = try #require(JobPage(["id": 11, "title": "화면 새로 짜기", "status": "running", "notes": [
            ["t": "자동 허용: 앱 위치를 읽으려고 · ls -al", "step": 0], ["t": "뼈대를 잡았어요", "step": 0], ["t": "ls -al /tmp"],
        ]]))
        #expect(page.notes.map(\.text) == ["앱 위치를 읽으려고", "뼈대를 잡았어요"])
        #expect(page.notes.map(\.isAllowed) == [true, false])
    }

    @Test func the_time_between_words_is_padded_only_in_past_talks() throws {
        let at = try #require(Calendar.current.date(bySettingHour: 9, minute: 5, second: 0, of: .now))
        #expect(Moment.mark(at).hasSuffix(" 9:05"))
        #expect(Moment.mark(at, isPadded: true).hasSuffix(" 09:05"))
    }

    @Test func a_name_takes_the_ending_that_fits_it() {
        let isKorean = Call.language == "ko"
        #expect("가을 여행".josa("으로", "로", rieul: "로") == (isKorean ? "가을 여행으로" : "가을 여행"))
        #expect("그 밖의 일".josa("으로", "로", rieul: "로") == (isKorean ? "그 밖의 일로" : "그 밖의 일"))
        #expect("plop".josa("으로", "로") == (isKorean ? "plop 로" : "plop"))
        #expect("숙소".particle("을", "를") == (isKorean ? "를" : ""))
    }
}
