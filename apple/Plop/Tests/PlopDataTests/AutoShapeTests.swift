import Foundation
import PlopData
import Testing

/// 예약, 밖에서 온 신호, 기능의 계획을 읽는 것과 손으로 고른 때를 말로 바꾸는 것.
@Suite struct AutoShapeTests {
    private func at(_ hour: Int, _ minute: Int) throws -> Date {
        try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: 28, hour: hour, minute: minute)))
    }

    @Test func a_time_picked_by_hand_is_said_the_way_the_core_reads_it() throws {
        let nine = try at(9, 0), late = try at(18, 5), noon = try at(12, 0), midnight = try at(0, 30)
        #expect(Rhythm(.once, at: nine).words == "2026년 12월 28일 오전 9시")
        #expect(Rhythm(.daily, at: late).words == "매일 오후 6시 5분")
        #expect(Rhythm(.daily, at: noon).words == "매일 오후 12시")
        #expect(Rhythm(.daily, at: midnight).words == "매일 오전 12시 30분")
        #expect(Rhythm(.weekly, at: nine, weekdays: [4, 0]).words == "매주 월요일 금요일 오전 9시")
        #expect(Rhythm(.weekly, at: nine, weekdays: []).words == nil)
        #expect(Rhythm(.monthly, at: nine, day: 25).words == "매달 25일 오전 9시")
        #expect(Rhythm(.monthly, at: nine, day: -1).words == "매달 마지막 날 오전 9시")
        #expect(Rhythm(.every, minutes: 30).words == "30분마다" && Rhythm(.every, minutes: 180).words == "3시간마다")
    }

    @Test func a_booking_opens_in_the_hand_picker_with_its_own_time() throws {
        let weekly = try #require(Booking(["id": 1, "title": "정리", "rule": ["type": "weekly", "days": [0, 2], "at": "09:05"]]))
        #expect(Rhythm(weekly)?.words == "매주 월요일 수요일 오전 9시 5분")
        let nth = try #require(Booking(["id": 2, "title": "모임", "rule": ["type": "monthly", "nth": 2, "wd": 3, "at": "19:00"]]))
        #expect(Rhythm(nth) == nil)
    }

    @Test func a_booking_knows_the_days_it_falls_on() throws {
        func days(_ rule: JSON, _ more: [String: JSON] = [:]) throws -> [Int] {
            var json: [String: JSON] = ["id": 1, "title": "일", "status": "on", "next": "2026-10-16T09:00", "rule": rule]
            json.merge(more) { $1 }
            let first = try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 10, day: 1)))
            let last = try #require(Calendar.current.date(from: DateComponents(year: 2026, month: 10, day: 31)))
            return try #require(Booking(.object(json))).days(from: first, through: last).map { Calendar.current.component(.day, from: $0) }
        }
        #expect(try days(["type": "once"]) == [16])
        #expect(try days(["type": "daily"], ["left": 3]) == [16, 17, 18])
        #expect(try days(["type": "weekly", "days": [0, 4]]) == [16, 19, 23, 26, 30])
        #expect(try days(["type": "weekly", "days": [4], "every": 2]) == [16, 30])
        #expect(try days(["type": "monthly", "day": 25]) == [25])
        #expect(try days(["type": "monthly", "day": -1]) == [31])
        #expect(try days(["type": "monthly", "nth": 4, "wd": 2]) == [28])
        #expect(try days(["type": "daily"], ["status": "paused"]) == [])
    }

    @Test func what_came_in_from_outside_keeps_who_and_what_became_of_it() throws {
        let page = try #require(
            SignalPage([
                "sources": [["id": "hook", "label": "다른 앱이 알리면", "on": true, "hook": ["url": "http://127.0.0.1/signal", "header": "X-Key", "own_key": false]]],
                "allow": ["hook": ["*"], "mail": ["a@example.com"]],
                "recent": [
                    ["id": 2, "source": "hook", "title": "빌드가 끝났어요", "who": "단축어", "trusted": 1, "state": "go", "thread": 48],
                    ["id": 1, "source": "mail", "title": "모르는 말", "state": "이상한 값"],
                ],
            ]))
        #expect(page.sources[0].door?.header == "X-Key" && page.sources[0].door?.hasKey == false)
        #expect(page.trusted["mail"] == ["a@example.com"])
        #expect(page.recent.map(\.state) == [.go, .held])
        #expect(page.recent[0].thread == 48 && page.recent[0].isTrusted)
    }

    @Test func an_addon_says_its_time_the_way_a_booking_does() throws {
        func when(_ label: String) throws -> String? { try #require(Addon(["id": "a", "when_label": .string(label)])).when }
        #expect(try when("매일 23:00") == "매일 오후 11시")
        #expect(try when("평일 07:20") == "평일 오전 7시 20분")
        #expect(try when("매일 8시~21시 3시간마다") == "매일 8시~21시 3시간마다")
    }

    @Test func a_plan_knows_when_it_is_still_being_made_and_when_it_is_over() throws {
        func plan(_ state: String) throws -> AddonPlan { try #require(AddonPlan(["id": "p1", "state": .string(state), "text": "아침 정리"])) }
        #expect(try plan("thinking").isThinking && !plan("thinking").isOver)
        #expect(try !plan("draft").isThinking && !plan("draft").isOver)
        for state in ["attached", "sent", "dropped"] { #expect(try plan(state).isOver) }
    }

    @Test func a_memo_finds_its_project_under_either_name() {
        #expect(Memo(["id": 1, "program": "가을 여행"])?.project == "가을 여행")
        #expect(Memo(["id": 1, "project": "빵집", "program": "가을 여행"])?.project == "빵집")
    }
}
