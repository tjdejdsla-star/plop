import Foundation
import Testing
@testable import PlopData

@Suite struct AddressTests {
    @Test func a_name_in_an_address_is_escaped() {
        #expect(API.room("여름/가을 여행?").call.path == "/project/%EC%97%AC%EB%A6%84%2F%EA%B0%80%EC%9D%84%20%EC%97%AC%ED%96%89%3F/room?desktop=1")
        #expect(API.find("a&b=c", in: .file).call.path == "/find?limit=40&q=a%26b%3Dc&where=file")
    }

    @Test func only_places_that_take_answers_are_pressed() {
        #expect(API.given(path: "/ask/3", body: ["allow": true])?.path == "/ask/3")
        #expect(API.given(path: "/addons/plan/p1/attach", body: nil)?.body == Data("{}".utf8))
        for bad in ["/internal/link/forget", "https://example.com/ask/3", "//ask/3", "/ask/../internal/link", "/ask/3 HTTP", "/permissions", ""] {
            #expect(API.given(path: bad, body: [:]) == nil, "\(bad)")
        }
    }

    @Test func a_line_is_sent_with_only_what_was_chosen() throws {
        var line = Line("표로 정리해 줘", mode: .task, thread: 12, project: "여행", engine: "claude", model: "opus", level: .auto)
        line.files = [.init(name: "사진.jpg", type: "image/jpeg", data: Data([1, 2, 3]))]
        let body = try #require(API.send(line).call.body.flatMap { JSON(reading: $0) })
        #expect(body["text"] == "표로 정리해 줘" && body["mode"] == "task" && body["thread"] == 12 && body["room"] == "여행")
        #expect(body["engine"] == "claude:opus" && body["perm"] == "auto")
        #expect(body["files"][0]["data"] == "AQID")
        #expect(body["about"].isNull && body["folder"].isNull)
        #expect((8...64).contains(body["rid"].text?.count ?? 0))
    }

    @Test func a_part_of_a_film_is_asked_by_its_bytes() throws {
        let media = try #require(Media("/done/3/show/0"))
        #expect(API.media(media, bytes: 100..<200).headers["range"] == "bytes=100-199")
        #expect(Media("https://example.com/a.png") == nil)
        #expect(Media("//example.com/a.png") == nil)
    }
}

@Suite struct OutcomeTests {
    private let json: JSON = [
        "id": 5, "done_id": 31, "title": "표 정리", "at": "20:41", "day": "2026-12-23", "notif_stamp": "2026-12-23 20:41:10", "topic": "여행",
        "report": [
            "head": "**표**를 하나로 합쳤어요", "changes": [["before": "표 셋", "after": "표 하나"], "이름을 맞췄어요"], "missed": "그림은 못 옮겼어요",
            "evidence": ["합계가 같아요", ["text": "줄 수가 같아요"]], "evidence_n": 5, "said": "# 결과\n표를 합쳤어요",
            "judge": ["kind": "better", "label": "나아졌어요", "text": "짧아졌어요"], "checked": ["by": "gemini", "ok": true],
        ],
        "show": [["kind": "image", "url": "/done/31/show/0", "name": "표.png"], ["kind": "page"], ["kind": "page", "url": "https://example.com"]],
        "next": [
            ["id": "build", "label": "이대로 만들기", "do": "follow", "text": "만들어 줘", "primary": true],
            ["id": "share", "label": "보내기", "do": "share", "place": "row"], ["id": "odd", "label": "모르는 것", "do": "fly"],
            ["id": "link", "label": "열기", "do": "link", "url": "javascript:alert(1)"],
        ],
    ]

    @Test func a_result_is_read_whole() throws {
        let done = try #require(Outcome(json))
        #expect(done.id == 31 && done.job == 5 && done.project == "여행" && done.line == "표를 하나로 합쳤어요")
        #expect(done.report?.changes == [.init(before: "표 셋", after: "표 하나"), .init(before: nil, after: "이름을 맞췄어요")])
        #expect(done.report?.evidence == ["합계가 같아요", "줄 수가 같아요"] && done.report?.evidenceCount == 5)
        #expect(done.report?.verdict?.kind == .better && done.report?.review?.by == .gemini)
        #expect(done.shows.map(\.kind) == [.image, .page])
        #expect(done.shows[1].web?.host() == "example.com")
    }

    @Test func only_buttons_that_can_do_something_are_shown() throws {
        let done = try #require(Outcome(json))
        #expect(done.next.map(\.act) == [.follow("만들어 줘"), .share])
        #expect(done.next.map(\.isUpFront) == [true, false])
        var closed = json.fields
        closed["closed"] = ["why": "newer", "text": "새 결과가 있어요"]
        #expect(try #require(Outcome(.object(closed))).next.isEmpty)
    }
}

@Suite struct InboxTests {
    @Test func results_in_and_out_of_threads_stand_in_one_line_newest_first() throws {
        let json: JSON = [
            "count": 1, "me": [["id": 1, "title": "여행"]],
            "new": [["id": 2, "title": "표", "phase": "new", "updated": 1_766_400_000, "key": "t:2", "n": 2, "prev": [["job": 4, "title": "앞의 표", "at": "2025-12-20 10:00"]]]],
            "new_loose": [["job": 9, "title": "책 목록", "at": "2026-12-23 09:00", "key": "done|책", "n": 1]],
            "later": [["id": 5, "title": "나중", "later": 1_798_000_000]], "news": [["kind": "msg", "id": 3, "text": "새 판이 나왔어요", "day": "2026-12-23", "at": "09:00"]],
        ]
        let inbox = try #require(Inbox(json))
        #expect(inbox.results.map(\.id) == ["done|책", "t:2"])
        #expect(inbox.results[1].chat?.id == 2 && inbox.results[1].older.map(\.id) == [4] && inbox.results[1].count == 2)
        #expect(inbox.results[0].job == 9 && inbox.results[0].chat == nil)
        #expect(inbox.later.map(\.id) == [5] && inbox.news.map(\.text) == ["새 판이 나왔어요"])
    }

    @Test func a_pairing_code_says_when_it_ends() throws {
        let pairing = try #require(Pairing(["qr": "plop://pair", "expires_in": 120]))
        let left = try #require(pairing.until).timeIntervalSinceNow
        #expect(left > 110 && left <= 120)
    }
}

@Suite struct MemoTests {
    @Test func what_i_said_and_what_came_back_are_two_lines() throws {
        let memo = try #require(Memo([
            "id": 1, "kind": "note", "title": "전등", "state": "kept", "talk": [["me": "더 밝은 것은?", "re": "세 가지가 있어요", "at": 1_798_000_000], ["me": "값은?", "re": nil, "at": 1_798_000_100]],
            "files": [["n": 0, "kind": "사진", "name": "전등.jpg", "view": "image", "url": "/memos/1/files/0"], ["n": 1, "kind": "문서", "name": "값.txt", "view": "text", "url": "/memos/1/files/1", "cover": true]],
        ]))
        #expect(memo.lines.map(\.text) == ["더 밝은 것은?", "세 가지가 있어요", "값은?"] && memo.lines.map(\.isMine) == [true, false, true])
        #expect(memo.files.map(\.kind) == [.image, .doc] && memo.files.map(\.isCover) == [false, true])
        #expect(memo.files[0].media?.path == "/memos/1/files/0")
    }
}

@Suite struct WordsTests {
    @Test func words_come_in_english_too() throws {
        let english = try #require(Bundle.module.path(forResource: "en", ofType: "lproj").flatMap(Bundle.init))
        #expect(english.localizedString(forKey: "내 차례", value: nil, table: nil) == "Your turn")
    }
}

@Suite struct ThreadTests {
    @Test func a_running_step_and_its_result_share_a_place() throws {
        let running = try #require(Item(["kind": "step", "job": 5, "round": 2, "t": "정리", "s": "r"]))
        let done = try #require(Item(["kind": "result", "job": 5, "round": 2, "head": "끝났어요"]))
        #expect(running.id == done.id)
    }

    @Test func a_thread_opens_even_with_items_we_do_not_know() throws {
        let detail = try #require(
            Detail([
                "id": 12, "title": "여행 준비", "phase": "me",
                "need": ["kind": "ask", "form": "choose", "text": "어디로 갈까요?", "ref": "ask:7", "acts": [
                    ["id": "o0", "label": "바다", "rec": true, "call": ["path": "/ask/7", "body": ["pick": 0]]],
                    ["id": "o1", "label": "산", "call": ["path": "/internal/term/1", "body": [:]]],
                    ["id": "say", "label": "말로 답하기", "open": "compose"],
                ]],
                "items": [
                    ["kind": "opened", "at": 1_798_025_710], ["kind": "talk", "id": 3, "who": "me", "text": "여행 짜 줘", "at": 1_798_025_710.5],
                    ["kind": "future"], ["kind": "talk", "id": 4, "who": "plop", "text": "네", "done": false, "ai": "claude"],
                    ["kind": "answer", "q": "언제 갈까요?", "pick": "겨울", "ref": "ask:6"], ["kind": "talk", "id": 3, "who": "me", "text": "여행 짜 줘요"],
                ],
            ]))
        #expect(detail.items.map(\.id) == ["opened", "talk:4", "answer:ask:6", "talk:3"])
        let need = try #require(detail.chat.need)
        #expect(need.isChoice && need.ask == 7 && need.acts.count == 3)
        #expect(need.acts[0].isBest && need.acts[0].move == .call(API.answer(ask: 7, .pick(0))))
        #expect(need.acts[1].move == .none && need.acts[2].move == .write)
        #expect(detail.chat.mark == .mine)
    }

    @Test func a_room_keeps_every_line_apart() {
        let room = Room.list([
            ["k": "me", "text": "나눠 줘", "at": 10, "talk": 3], ["k": "sent", "entry": 1, "at": 11, "lines": [["id": 4, "title": "앞", "new": true, "phase": "run"]]],
            ["k": "step", "job": 8, "line": 4, "text": "읽는 중", "i": 1, "n": 3], ["k": "step", "job": 8, "line": 4, "text": "쓰는 중", "i": 2, "n": 3], ["k": "what"],
        ])
        #expect(room.count == 4 && Set(room.map(\.id)).count == 4)
    }
}

@Suite struct SettingTests {
    @Test func levels_go_from_narrow_to_wide() {
        #expect(Level.allCases.sorted() == [.read, .basic, .manual, .auto, .full])
        #expect(Level(rawValue: "super") == .full)
    }

    @Test func permissions_know_every_exception() throws {
        let p = try #require(
            Permission([
                "level": "auto", "level_threads": ["12": "read", "x": "auto"], "level_projects": ["여행": "super"], "level_engines": ["codex": "basic"],
                "items": [["id": "command", "label": "명령", "mode": "ask", "default": "remember", "modes": ["allow", "ask"]]],
                "manual_groups": [["title": "실행", "items": ["command", "none"]]], "ask_wait_min": 30,
            ]))
        #expect(p.level == .auto && p.threads == [12: .read] && p.projects == ["여행": .full] && p.engines == ["codex": .basic])
        #expect(p.kinds.first?.usual == .remember && p.groups.first?.kinds.map(\.id) == ["command"] && p.wait == 30)
    }

    @Test func the_two_old_numbers_still_make_a_usage() throws {
        let old = try #require(Usage(["five": 40, "week": 120, "fiveReset": "23:00"]))
        #expect(old.plans.first?.windows.map(\.share) == [0.4, 1])
        let new = try #require(Usage(["five": 40, "plans": [["ai": "codex", "name": "Codex", "windows": [["name": "이번 주", "pct": 12.5]]]]]))
        #expect(new.plans.map(\.ai) == [.codex] && new.plans[0].windows[0].share == 0.125)
    }

    @Test func a_booking_can_say_when_by_itself() throws {
        let weekly = try #require(Booking(["id": 1, "text": "회의록 정리", "status": "on", "rule": ["type": "weekly", "days": [0, 2], "at": "09:00"]]))
        #expect(weekly.when == "매주 월·수 09:00" && weekly.isOn)
        #expect(try #require(Booking(["id": 1, "say": "매일 아침 8시", "status": "paused"])).when == "매일 아침 8시")
        #expect(Booking.words(.every(120), at: nil) == "2시간마다")
    }

    @Test func broken_rows_never_take_the_good_ones_with_them() {
        let rows: [Memo] = (["items": [["id": 1, "title": "하나"], "글", ["title": "번호 없음"], nil, ["id": 2, "talk": 5, "files": "x"]]] as JSON)["items"].all()
        #expect(rows.map(\.id) == [1, 2])
    }
}
