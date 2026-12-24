import Foundation
import PlopData
import PlopStore
import Testing

@testable import PlopScreens

/// 첫 화면의 자리 셈: 물방울, 답, 줄이 서로 겹치지 않고 화면 안에 놓인다.
@Suite struct HomeFitTests {
    private func bottom(_ fit: HomeFit) -> CGFloat { fit.top + fit.radius * 2 + fit.gap + fit.rows }

    @Test(arguments: [480, 640, 726, 900], [0, 58, 320, 900]) func nothing_leaves_the_screen(height: CGFloat, rows: CGFloat) {
        // 답은 answerMost 보다 길면 그 안에서 구른다
        let most = HomeFit(height: height, largest: 80, rows: rows, answer: 0).answerMost
        for answer in [0, 60, 240, most] {
            let fit = HomeFit(height: height, largest: 80, rows: rows, answer: min(answer, most))
            #expect(fit.top >= 0)
            #expect(fit.radius >= HomeFit.least && fit.radius <= 80)
            #expect(fit.rows >= 0)
            #expect(bottom(fit) <= height + 0.5)
        }
    }

    @Test func many_rows_do_not_shrink_the_drop() {
        // 아이폰 하나(402x874)의 가운데
        let most = HomeFit.most(height: 610, largest: 67, row: 62, others: 114)
        #expect(most == 4)
        #expect(HomeFit(height: 610, largest: 67, rows: CGFloat(most) * 62 + 114, answer: 0).radius > 60)
        #expect(HomeFit.most(height: 300, largest: 67, row: 62, others: 114) == 3)
        #expect(HomeFit.most(height: 2000, largest: 80, row: 54, others: 56) == 6)
    }

    @Test func an_answer_lifts_the_drop_before_it_moves_the_rows() {
        let calm = HomeFit(height: 726, largest: 80, rows: 200, answer: 0)
        let told = HomeFit(height: 726, largest: 80, rows: 200, answer: 60)
        #expect(told.top < calm.top)
        #expect(told.radius == calm.radius)
        #expect(told.rows == calm.rows)
        #expect(abs((told.top + told.gap) - (calm.top + calm.gap)) < 0.5, "줄은 제자리에 있어야 한다")
    }
}

/// 새 답을 바로 내쉴지 품을지.
@Suite struct HomeTellingTests {
    @Test func an_answer_to_words_said_here_comes_right_out() {
        var telling = HomeTelling(seen: 10)
        #expect(telling.hear(12, isMine: true) == .say)
        #expect(telling.hear(12, isMine: true) == nil, "같은 답을 두 번 내쉬지 않는다")
    }

    @Test func an_answer_from_elsewhere_is_kept_until_pressed() {
        var telling = HomeTelling(seen: 10)
        #expect(telling.hear(12, isMine: false) == .keep)
        #expect(telling.seen == 10, "누르기 전에는 본 것이 아니다")
        telling.see(12)
        #expect(telling.seen == 12)
    }

    @Test func a_new_device_does_not_bring_up_an_old_answer() {
        var telling = HomeTelling(seen: nil)
        #expect(telling.hear(40, isMine: false) == nil)
        #expect(telling.hear(41, isMine: false) == .keep)
    }

    @Test func an_answer_already_read_is_not_told() {
        var telling = HomeTelling(seen: 20)
        #expect(telling.hear(18, isMine: false) == nil)
    }
}

/// 물방울 아래에 놓을 줄.
@Suite struct HomeRowTests {
    private func running(_ ids: ClosedRange<Int>) throws -> [Chat] {
        try ids.map { try #require(Chat(["id": .int($0), "title": .string("일 \($0)"), "phase": "run"])) }
    }
    private func turns(_ ids: ClosedRange<Int>) throws -> [Turn] {
        try ids.map {
            let need: JSON = ["ref": .string("job:\($0)"), "text": "해도 될까요?", "acts": [["key": "ok", "label": "허용"]]]
            return try #require(Chat(["id": .int($0), "title": .string("일 \($0)"), "phase": "me", "need": need]).flatMap(Turn.init))
        }
    }

    @Test func what_waits_for_me_does_not_push_out_what_is_going() throws {
        let rows = HomeRows(running: try running(1...9), turns: try turns(20...29), most: 6)
        #expect(rows.shown.map(\.id) == [20, 21, 1, 2, 3, 4])
        #expect(rows.going == [1, 2, 3, 4])
        #expect(rows.more == 13)
    }

    @Test func empty_seats_are_filled_with_my_turns() throws {
        #expect(HomeRows(running: try running(1...1), turns: try turns(20...29), most: 6).shown.map(\.id) == [20, 21, 22, 23, 24, 1])
        #expect(HomeRows(running: [], turns: try turns(20...29), most: 6).shown.count == 6)
        #expect(HomeRows(running: [], turns: [], most: 6).shown.isEmpty)
    }

    @Test func a_single_one_left_is_shown_instead_of_counted() throws {
        let rows = HomeRows(running: try running(1...3), turns: try turns(20...23), most: 6)
        #expect(rows.shown.count == 7)
        #expect(rows.more == 0)
    }

    @Test func a_thread_that_asks_is_one_row() throws {
        #expect(HomeRows(running: try running(20...21), turns: try turns(20...20), most: 6).shown.map(\.id) == [20, 21])
    }
}

/// 말로 한 답과 알리는 말을 가른다.
@Suite struct TalkAnswerTests {
    private func talk(_ json: JSON) throws -> Talk { try #require(Talk(json)) }

    @Test func words_that_became_work_are_not_an_answer() throws {
        let moved = try talk(["id": 1, "role": "hub", "text": "바로 시작할게요.", "done": true, "extra": ["moved": ["to": "task", "jobs": [3]]], "thread": ["id": 4]])
        #expect(!moved.isAnswer)
        #expect(moved.isHanded)
    }

    @Test func what_i_pointed_at_and_the_project_are_taken_off_my_words() throws {
        let mine = try talk(["id": 1, "role": "me", "text": "> 세 곳이에요.\n\n둘째가 좋아\n(프로젝트: 가을 여행)"])
        #expect((mine.quote, mine.text, mine.topic) == ("세 곳이에요.", "둘째가 좋아", "가을 여행"))
        #expect(try talk(["id": 2, "role": "me", "text": "비 와? (내일)"]).text == "비 와? (내일)")
    }

    @Test func an_answer_that_also_started_work_is_still_an_answer() throws {
        let both = try talk(["id": 1, "role": "hub", "text": "화요일이에요. 표도 만들게요.", "done": true, "extra": ["then": ["jobs": [3]]]])
        #expect(both.isAnswer)
        #expect(!both.isHanded)
    }

    @Test func a_warning_without_an_ai_is_not_an_answer() throws {
        #expect(!(try talk(["id": 1, "role": "hub", "text": "서버가 응답하지 않아요", "done": true, "thread": ["id": 4, "title": "서버"]]).isAnswer))
    }

    @Test func plain_words_and_words_in_a_thread_are_answers() throws {
        #expect(try talk(["id": 1, "role": "hub", "text": "비가 와요.", "done": true]).isAnswer)
        #expect(try talk(["id": 1, "role": "hub", "text": "넷이에요.", "done": true, "engine": "claude:sonnet", "thread": ["id": 4, "title": "숙소"]]).isAnswer)
        #expect(!(try talk(["id": 1, "role": "me", "text": "비 와?"]).isAnswer))
    }
}

/// 지난 대화를 잇는 법과 찾는 법.
@Suite struct RecordTests {
    private func talk(_ id: Int, _ role: String, _ text: String, _ day: String, _ time: String) -> Home.Row {
        .talk(Talk(["id": .int(id), "role": .string(role), "text": .string(text), "day": .string(day), "at": .string(time), "done": true])!)
    }

    private var rows: [Home.Row] {
        [
            .day("어제"), talk(1, "me", "비 와?", "2026-10-14", "09:00"), talk(2, "hub", "안 와요.", "2026-10-14", "09:01"),
            talk(3, "me", "전시 알려 줘", "2026-10-14", "15:00"), talk(4, "hub", "세 곳이에요.", "2026-10-14", "15:02"),
            .day("오늘"), talk(5, "me", "고마워", "2026-10-15", "08:00"), talk(6, "hub", "네.", "2026-10-15", "08:01"),
        ]
    }

    private func timed(_ turns: [RecordTurn]) -> [Int] { turns.filter { $0.time != nil }.map(\.id) }

    @Test func the_time_is_written_after_a_long_rest_and_on_a_new_day() {
        #expect(RecordTurn.all(rows).map(\.id) == [1, 2, 3, 4, 5, 6])
        #expect(timed(RecordTurn.all(rows)) == [1, 3, 5])
    }

    @Test func starting_fresh_writes_the_time_again() {
        #expect(timed(RecordTurn.all(rows, cuts: [5])) == [1, 3, 5, 6])
    }

    @Test func the_same_answer_twice_in_a_row_is_one_line() {
        let twice = [talk(1, "me", "표", "2026-10-15", "08:00"), talk(2, "hub", "바로 시작할게요.", "2026-10-15", "08:01"), talk(3, "hub", "바로 시작할게요.", "2026-10-15", "08:01")]
        #expect(RecordTurn.all(twice).map(\.id) == [1, 3])
    }

    @Test func words_stand_closer_when_one_side_goes_on() {
        let book = RecordBook()
        book.take([talk(1, "me", "비 와?", "2026-10-15", "08:00"), talk(2, "me", "내일은?", "2026-10-15", "08:01"), talk(3, "hub", "안 와요.", "2026-10-15", "08:01")], cuts: [])
        let gaps = book.lines.map { if case .turn(_, let gap) = $0 { gap } else { -1 } }
        #expect(gaps == [0, RecordGap.same, RecordGap.turn])
    }

    @Test func finding_shows_only_the_words() {
        let book = RecordBook()
        book.take(rows, cuts: [])
        book.text = "전시"
        #expect(book.lines.map(\.id) == ["hit:3"])
        book.text = "없는 말"
        #expect(book.lines.isEmpty)
        book.text = ""
        #expect(book.lines.map(\.id).contains("talk:3"))
    }

    @Test func only_the_last_twenty_cuts_are_kept() {
        let words = (1...30).reduce("") { RecordCuts.add($1, to: $0) }
        #expect(RecordCuts.read(words) == Set(11...30))
    }
}

/// 받아 둔 말: 본체가 받는 것만 눌리게 한다. 기다리는 말에는 다시 넣기(go)가 없고, 지운 말은 다시 보이지 않는다.
@Suite struct HeldTests {
    @Test func a_held_line_says_why_it_waits() {
        let line = Held(["id": 3, "title": "표 만들어 줘", "state": "wait", "why": "none"])
        #expect(line?.state == .wait)
        #expect(line?.cause == .noAI)
        let missed = Held(["id": 4, "title": "10분 뒤 알려 줘", "state": "skipped", "why": "limit", "note": "때가 지났어요"])
        #expect(missed?.state == .skipped)
        #expect(missed?.note == "때가 지났어요")
        #expect(Held(["id": 5, "title": "글"])?.state == .wait)
    }
}
