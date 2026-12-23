import Foundation
import Testing
@testable import PlopData

@Suite struct ParseTests {
    @Test func every_kind_of_value_is_read() {
        let json = JSON(reading: #" {"a": [1, -2, 3.5, true, false, null, "글"], "b": {}} "#)
        #expect(json?["a"] == [1, -2, 3.5, true, false, nil, "글"])
        #expect(json?["b"] == .object([:]))
        #expect(JSON(reading: "[]") == .array([]))
        #expect(JSON(reading: "7") == 7)
    }

    @Test func escapes_are_undone() {
        let json = JSON(reading: #"["줄\n바꿈\t\"따옴표\" \\ \/ \b\f\r", "\u314b\u314B", "여덟 글자를 넘긴 뒤의 \"표\" 와 그 뒤의 긴 글"]"#)
        #expect(json?[0] == "줄\n바꿈\t\"따옴표\" \\ / \u{8}\u{c}\r")
        #expect(json?[1] == "ㅋㅋ")
        #expect(json?[2] == "여덟 글자를 넘긴 뒤의 \"표\" 와 그 뒤의 긴 글")
    }

    @Test func a_split_character_is_joined_and_half_of_one_does_no_harm() {
        #expect(JSON(reading: #""\ud83d\udca7""#) == "\u{1F4A7}")
        #expect(JSON(reading: #""\ud83d 끝""#) == "\u{FFFD} 끝")
        #expect(JSON(reading: #""\ud83d\u0041""#) == "\u{FFFD}A")
        #expect(JSON(reading: #""\udca7""#) == "\u{FFFD}")
    }

    @Test func numbers_keep_their_value() {
        #expect(JSON(reading: "1798025710.533775") == .double(1_798_025_710.533775))
        #expect(JSON(reading: "-0.5") == -0.5)
        #expect(JSON(reading: "1e3") == .double(1000))
        #expect(JSON(reading: "2.5E-2") == .double(0.025))
        #expect(JSON(reading: "9223372036854775807") == .int(.max))
        #expect(JSON(reading: "9223372036854775808") == .double(9_223_372_036_854_775_808))
        #expect(JSON(reading: "0.1234567890123456789") == .double(0.1234567890123456789))
        #expect(JSON(reading: "-") == nil)
        #expect(JSON(reading: "1e999") == nil)
    }

    @Test func a_cut_or_broken_text_is_refused_wherever_it_ends() {
        let whole = #"{"a": [1, 2.5, "글\n", {"b": null}], "c": true}"#
        #expect(JSON(reading: whole) != nil)
        let bytes = Data(whole.utf8)
        for end in 0..<bytes.count { #expect(JSON(reading: bytes.prefix(end)) == nil) }
        for bad in ["{\"a\" 1}", "[1,]", "[1 2]", "{,}", "tru", "\"\\q\"", "\"\\u12\"", "[1] 2", "{\"a\":1,}"] {
            #expect(JSON(reading: bad) == nil, "\(bad)")
        }
    }

    @Test func a_very_deep_text_is_refused_instead_of_crashing() {
        #expect(JSON(reading: String(repeating: "[", count: 100) + String(repeating: "]", count: 100)) != nil)
        #expect(JSON(reading: String(repeating: "[", count: 100_000)) == nil)
        #expect(JSON(reading: String(repeating: "{\"a\":", count: 100_000)) == nil)
    }

    @Test func broken_utf8_is_read_with_a_mark_in_its_place() {
        #expect(JSON(reading: Data([0x22, 0xFF, 0x41, 0x22])) == "\u{FFFD}A")
    }

    @Test func what_is_written_reads_back_the_same() {
        let json: JSON = [
            "글": "따옴표\" 빗금\\ 줄\n칸\t \u{1}\u{1F} 끝", "수": [1, -5, 0.1, 1e300], "빈": [:], "없음": nil, "참": true,
            "깊이": [["안": [[["더": "\u{1F4A7}"]]]]],
        ]
        #expect(JSON(reading: json.data) == json)
        #expect(JSON(reading: json.string) == json)
    }

    @Test func it_agrees_with_foundation_on_a_long_text() throws {
        var seed = 7
        func next(_ n: Int) -> Int {
            seed = (seed &* 1_103_515_245 &+ 12345) & 0x7FFF_FFFF
            return seed % n
        }
        func made(_ depth: Int) -> Any {
            switch depth == 0 ? next(4) : next(6) {
            case 0: next(1_000_000) - 500_000
            case 1: Double(next(1_000_000)) / 997
            case 2: next(2) == 0
            case 3: String((0..<next(60)).map { _ in ["가", "\"", "\\", "\n", "a", "\u{1F4A7}", " ", "힣"][next(8)] }.joined())
            case 4: (0..<next(6)).map { _ in made(depth - 1) }
            default: Dictionary((0..<next(6)).map { ("k\($0)", made(depth - 1)) }) { $1 }
            }
        }
        for _ in 0..<200 {
            let object = ["값": made(4)]
            let data = try JSONSerialization.data(withJSONObject: object)
            let mine = try #require(JSON(reading: data))
            let back = try JSONSerialization.jsonObject(with: mine.data)
            #expect((back as? NSDictionary) == (object as NSDictionary))
        }
    }
}

@Suite struct PlainTests {
    @Test func marks_paths_and_commands_are_not_shown() {
        #expect(Plain.line("## **회의록**을 `정리`했어요") == "회의록을 정리했어요")
        #expect(Plain.line("- [ ] 표 만들기") == "표 만들기")
        #expect(Plain.line("PR #12 · 검사 3개 통과") == "PR #12 · 검사 3개 통과" && Plain.line("#7 표 만들기") == "표 만들기")
        #expect(Plain.line("[자세히](https://example.com/a) 봐 주세요") == "자세히 봐 주세요")
        #expect(Plain.line("/Users/someone/작업/표.xlsx 를 고쳤어요") == "표.xlsx 를 고쳤어요")
        #expect(Plain.line("git push origin main") == nil)
        #expect(Plain.line("$ ls -al\n다 됐어요") == "다 됐어요")
    }

    /// 바이트만 훑는 빠른 길이 하나씩 뜯어보는 길과 같은 답을 내야 한다.
    @Test func odd_looking_lines_are_not_let_through() {
        #expect(Plain.line("- 하나") == "하나" && Plain.line("> 인용") == "인용" && Plain.line("  앞이 빈 줄  ") == "앞이 빈 줄")
        #expect(Plain.line("하나  둘") == "하나 둘" && Plain.line("하나\r\n둘") == "하나")
        #expect(Plain.line("자동 허용: 파일") == nil && Plain.line("자동으로 할 일") == "자동으로 할 일")
        #expect(Plain.line("npm run build") == nil && Plain.line("hello there") == "hello there" && Plain.line("Hello") == "Hello")
        #expect(Plain.line("…") == nil && Plain.line("— · —") == nil && Plain.line("") == nil && Plain.line("7") == "7")
        #expect(Plain.line("“낮”이 좋아요…") == "“낮”이 좋아요…" && Plain.line("% ls") == nil && Plain.line("50% 됐어요") == "50% 됐어요")
    }

    @Test func ordinary_words_are_left_alone() {
        for text in ["낮/밤 색을 골라 주세요", "3 - 2 = 1", "git 기록을 정리했어요", "https://example.com 을 봤어요", "2026/12/23 회의", "a_b_c"] {
            #expect(Plain.line(text) == text)
        }
    }

    @Test func a_job_number_becomes_a_word() {
        #expect(Plain.line("일 #12 를 마쳤어요") == "그 일을 마쳤어요")
        #expect(Plain.line("일 #12 끝") == "그 일 끝")
        #expect(Plain.line("#7 끝났어요") == "끝났어요")
    }

    @Test func many_lines_stay_many_lines() {
        #expect(Plain.text("# 제목\n\n\n첫 줄\ncd /tmp\n둘째 줄\n\n") == "제목\n\n첫 줄\n둘째 줄")
        #expect(Plain.text("```\n```") == nil)
    }
}

@Suite struct MomentTests {
    private func at(_ said: String) throws -> Date { try #require(Date(said: said)) }

    @Test func days_are_called_as_people_call_them() throws {
        let now = try at("2026-12-23 20:41")
        #expect(Moment.day(try at("2026-12-23 00:01"), now: now) == say("오늘"))
        #expect(Moment.day(try at("2026-12-22 23:59"), now: now) == say("어제"))
        #expect(Moment.ago(try at("2026-12-23 20:40"), now: now) == say("\(1)분 전"))
        #expect(Moment.ago(try at("2026-12-23 20:41"), now: now) == say("방금"))
        #expect(Moment.ago(try at("2026-12-23 08:00"), now: now) == say("\(12)시간 전"))
        // 20시간 전이라도 날이 바뀌었으면 어제다
        #expect(Moment.ago(try at("2026-12-22 23:30"), now: now) == say("어제"))
        #expect(Moment.next(try at("2026-12-24 09:00"), now: now).hasPrefix(say("내일")))
    }

    @Test func a_day_is_named_only_where_it_turns() throws {
        var line = DayLine()
        #expect(line.turn(to: try at("2026-12-21 23:59")) != nil)
        #expect(line.turn(to: try at("2026-12-21 23:59")) == nil)
        #expect(line.turn(to: nil) == nil)
        #expect(line.turn(to: try at("2026-12-22 00:00")) != nil)
    }
}

@Suite struct TimeTests {
    @Test func a_written_time_is_read_as_this_computers_time() throws {
        let at = try #require(Date(said: "2026-12-23 20:41"))
        let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: at)
        #expect([parts.year, parts.month, parts.day, parts.hour, parts.minute] == [2026, 12, 23, 20, 41])
        #expect(Date(said: "2026-12-23T20:41:00") == at)
        #expect(Date(day: "2026-12-23", time: "20:41") == at)
        // 뒤에 시차가 붙으면 이 컴퓨터가 어디에 있든 같은 때다
        #expect(Date(said: "2026-12-23T22:10+09:00") == Date(timeIntervalSince1970: 1_798_031_400))
        #expect(Date(said: "2026-12-23T13:10:00.250Z") == Date(timeIntervalSince1970: 1_798_031_400))
        #expect(Date(said: "2026-12-23T09:40:00-0330") == Date(timeIntervalSince1970: 1_798_031_400))
        #expect(Date(said: "20:41") == nil)
        #expect(Date(said: "2026-13-40") == nil)
        #expect(Date(said: "99999999999-1-1") == nil)
    }
}
