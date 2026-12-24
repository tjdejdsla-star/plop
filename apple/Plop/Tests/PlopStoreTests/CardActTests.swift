import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 카드에서 답하는 여러 길. 어느 것이든 화면이 먼저 바뀌고, 안 되면 돌아오고, 거둘 수 있는 것은 거둔다.
@Suite struct CardActTests {
    /// 밖으로 보내는 것: 누르고 5초 뒤에 한다.
    private let sending: JSON = [
        "asks": [
            [
                "id": 7, "kind": "플롭 직접 전송", "title": "메일 보내기",
                "card": [
                    "kind": "ask", "text": "예약 안내를 보낼까요?", "ref": "ask:7",
                    "acts": [
                        ["id": "allow", "label": "보내기", "call": ["path": "/ask/7", "body": ["allow": true, "after": 5]]],
                        ["id": "deny", "label": "거절", "call": ["path": "/ask/7", "body": ["allow": false]]],
                    ],
                ],
            ]
        ]
    ]

    private func holding(_ left: Double) -> JSON {
        ["ok": true, "hold": ["left": .double(left), "text": "{n}초 뒤에 보내요", "undo": ["path": "/ask/7/undo", "body": [:]]]]
    }

    @Test func a_sending_waits_in_its_place_and_can_be_taken_back() async throws {
        let (plop, fake) = try await joined(sending)
        fake.answer("/ask/7", holding(5))
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.first), on: turn)
        // 본체가 답하기 전에도 거둘 수 있는 한 줄이 보인다
        #expect(plop.work.count == 1 && plop.work.turns.first?.need.hold != nil)
        try await until("본체의 말로 바뀐다") { plop.work.turns.first?.need.hold?.line(left: 3) == "3초 뒤에 보내요" }
        #expect(body(fake.calls(.post).first)["after"] == 5)
        plop.takeBack(try #require(plop.work.turns.first))
        #expect(plop.work.turns.first?.need.hold == nil, "단추가 돌아온다")
        try await until("거뒀다고 말한다") { fake.calls(.post).last?.path == "/ask/7/undo" }
    }

    @Test func when_the_wait_is_over_the_card_goes_by_itself() async throws {
        let (plop, fake) = try await joined(sending)
        fake.answer("/ask/7", holding(0.2))
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.first), on: turn)
        try await until("몇 초가 지나면 사라진다", within: .seconds(2)) { plop.work.count == 0 }
    }

    @Test func a_refused_sending_brings_the_buttons_back() async throws {
        let (plop, fake) = try await joined(sending)
        fake.refuse("/ask/7", 409, "이미 답했어요.")
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.first), on: turn)
        try await until("까닭을 말한다") { plop.word?.kind == .fault }
        #expect(plop.work.count == 1 && plop.work.turns.first?.need.hold == nil)
    }

    private let check: JSON = [
        "inbox": [
            "pending": [
                [
                    "id": 12, "title": "첫 화면", "phase": "me",
                    "need": [
                        "kind": "check", "text": "배치를 봐 주세요.", "ref": "mine:m3",
                        "acts": [["id": "ok", "label": "좋아요", "call": ["path": "/mine/m3", "body": ["done": true]]], ["id": "fix", "label": "고칠 곳 말하기", "open": "compose"]],
                        "close": ["path": "/mine/m3/drop", "body": [:], "undo": ["path": "/mine/m3", "body": ["done": false]]],
                        "write": ["path": "/mine/m3/say", "key": "text", "body": ["from": "card"], "hint": "다르게 쓰기"],
                    ],
                ]
            ]
        ]
    ]

    @Test func closing_a_card_says_so_and_can_be_undone() async throws {
        let (plop, fake) = try await joined(check)
        plop.close(try #require(plop.work.turns.first))
        #expect(plop.work.count == 0)
        try await until("되돌릴 수 있다고 말한다") { plop.word?.kind == .undo }
        #expect(fake.calls(.post).map(\.path) == ["/mine/m3/drop"])
        plop.undo()
        try await until("되돌린다") { fake.calls(.post).count == 2 }
        #expect(fake.calls(.post)[1].path == "/mine/m3" && body(fake.calls(.post)[1]) == ["done": false])
    }

    @Test func words_go_with_what_the_card_said_to_send() async throws {
        let (plop, fake) = try await joined(check)
        let turn = try #require(plop.work.turns.first)
        plop.write("   \n", to: turn)
        #expect(plop.work.count == 1, "빈 글은 답이 아니다")
        plop.write(" 사진을 더 크게 \n", to: turn)
        #expect(plop.work.count == 0)
        try await until("보낸다") { fake.calls(.post).count == 1 }
        #expect(fake.calls(.post)[0].path == "/mine/m3/say" && body(fake.calls(.post)[0]) == ["from": "card", "text": "사진을 더 크게"])
    }

    @Test func an_answer_says_what_was_pressed_when_the_computer_is_silent() async throws {
        let (plop, fake) = try await joined(check)
        fake.answer("/mine/m3", ["ok": true])
        let turn = try #require(plop.work.turns.first)
        plop.press(turn.need.acts[0], on: turn)
        try await until("누른 단추의 이름이 남는다") { plop.word?.text.contains("좋아요") == true }
    }

    @Test func a_sending_that_is_not_held_says_so_too() async throws {
        let (plop, fake) = try await joined(sending)
        fake.answer("/ask/7", ["ok": true])
        let turn = try #require(plop.work.turns.first)
        plop.press(try #require(turn.need.acts.first), on: turn)
        try await until("누른 단추의 이름이 남는다") { plop.word?.text.contains("보내기") == true }
        #expect(plop.work.count == 0)
    }

    @Test func a_button_the_screen_must_do_is_handed_back_and_nothing_is_sent() async throws {
        let (plop, fake) = try await joined(check)
        let turn = try #require(plop.work.turns.first)
        #expect(plop.press(turn.need.acts[1], on: turn) == .write)
        #expect(plop.work.count == 1 && fake.calls(.post).isEmpty)
    }

    @Test func allowing_all_once_leaves_what_the_computer_did_not_count() async throws {
        func ask(_ id: Int, batch: Bool) -> JSON {
            [
                "id": .int(id), "kind": "명령",
                "card": [
                    "kind": "ask", "text": .string("명령 \(id)"), "ref": .string("ask:\(id)"), "batch": .bool(batch),
                    "acts": [["id": "allow", "label": "허용", "call": ["path": .string("/ask/\(id)"), "body": ["allow": true]]]],
                ],
            ]
        }
        let (plop, fake) = try await joined(["asks": [ask(7, batch: true), ask(8, batch: true), ask(9, batch: false)]])
        fake.answer("/asks/selected", ["decided": [7]])
        fake.slow(.milliseconds(30))
        plop.onceAll(plop.work.turns)
        #expect(plop.work.turns.map(\.need.ask) == [9], "묶을 수 없는 것은 그대로 둔다")
        try await until("하나는 돌아온다") { Set(plop.work.turns.map(\.need.ask)) == [8, 9] }
        #expect(body(fake.calls(.post).first) == ["ids": [7, 8], "allow": true])
        #expect(plop.word?.text.contains("1") == true)
    }
}

@Suite struct ResultActTests {
    @Test func a_line_under_a_result_calls_what_it_says() async throws {
        let (plop, fake) = try await joined([:])
        let act = try #require(Need.Act(["id": "undo", "label": "되돌리기", "call": ["path": "/jobs/3/undo_merge", "body": [:]]]))
        #expect(plop.press(act, job: 3, thread: 12) == nil)
        try await until("보낸다") { fake.calls(.post).map(\.path) == ["/jobs/3/undo_merge"] }
    }

    @Test func a_link_is_made_for_a_while_and_closed() async throws {
        let now = Int(Date.now.timeIntervalSince1970)
        let share: JSON = ["id": "s1", "job": 3, "title": "표", "url": "https://share.example.com/s1", "until": .int(now + 86_400), "live": true]
        let (plop, fake) = try await joined([:], answers: ["/share": share, "/shares": ["items": [share]]])
        let made = await plop.share(job: 3, days: 7)
        #expect(body(fake.calls(.post).first)["days"] == 7)
        #expect(made != nil)
        let open = await plop.shares(of: 3), other = await plop.shares(of: 4)
        #expect(open.count == 1 && other.isEmpty)
        plop.stop(try #require(open.first))
        try await until("닫는다") { fake.calls(.post).last?.path == "/share/s1/stop" }
    }

    @Test(arguments: [("/jobs/3/file", 3), ("/done/21/show/1", 21), ("/memos/3/file", nil), ("/done/x/show", nil)] as [(String, Int?)])
    func a_show_knows_the_job_it_came_from(path: String, job: Int?) throws {
        #expect(Show(.image, try #require(Media(path))).job == job)
    }

    @Test func a_saved_file_has_an_ending_an_app_can_open() throws {
        let media = try #require(Media("/done/3/show/0?v=2"))
        #expect(Show(.image, media, name: "첫 화면").fileName == "첫 화면.png")
        #expect(Show(.pdf, media, name: "이름표.pdf").fileName == "이름표.pdf")
        // 이름이 없으면 본체의 자리 이름이 아니라 어느 일의 것인지로 부른다
        #expect(Show(.page, media).fileName == "plop-3.html")
        #expect(Show(.image, media, name: "표지 v1.2 초안").fileName == "표지 v1.2 초안.png")
    }

    /// 앞의 결과가 있는 이어 하기를 멈추면 본체는 그 결과로 되돌린다. "되돌리기"를 두면 누를 때마다 거절당한다.
    @Test(arguments: [("queued", true, false), ("queued", false, true), ("running", true, false), ("running", false, true)])
    func stopping_offers_a_way_back_only_when_there_is_one(status: String, hasResult: Bool, canUndo: Bool) async throws {
        let result: JSON = hasResult ? ["summary": "시안 세 가지"] : .null
        let (plop, fake) = try await joined(["jobs": [["id": 4, "title": "표지", "status": .string(status), "result": result]]])
        plop.cancel(job: 4)
        try await until("멈췄다고 말한다") { plop.word != nil }
        #expect(plop.word?.kind == (canUndo ? .undo : .plain))
        #expect(fake.calls(.post).map(\.path) == ["/jobs/4/cancel"])
    }

    /// 본체의 retry 는 멈춘 일만 받는다. 끝난 일의 "다시 하기"를 그리로 보내면 늘 거절당한다.
    @Test func doing_a_finished_job_again_goes_another_way() async throws {
        let (plop, fake) = try await joined([
            "jobs": [["id": 4, "title": "표지", "status": "failed"]], "done": [["id": 9, "done_id": 90, "title": "메뉴 사진", "summary": "맞췄어요"]],
        ])
        plop.retry(job: 4)
        plop.retry(job: 9)
        try await until("둘 다 보낸다") { fake.calls(.post).count == 2 }
        #expect(Set(fake.calls(.post).map(\.path)) == ["/jobs/4/retry", "/jobs/9/config"])
        #expect(body(fake.calls(.post).first { $0.path == "/jobs/9/config" })["rerun"] == true)
    }
}
