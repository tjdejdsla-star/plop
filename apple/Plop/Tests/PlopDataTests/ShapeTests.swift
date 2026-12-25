import Foundation
import Testing
@testable import PlopData

@Suite struct JobTests {
    private func phase(_ json: JSON) -> Job.Phase? {
        var all = json.fields
        all["id"] = 1
        all["title"] = "표 만들기"
        return Job(.object(all))?.phase
    }

    @Test func the_phase_is_told_once_and_right() {
        #expect(phase(["status": "planning"]) == .sorting)
        #expect(phase(["status": "queued"]) == .waiting(why: nil))
        #expect(phase(["status": "queued", "wait_why": "앞의 일이 끝나면 시작"]) == .waiting(why: "앞의 일이 끝나면 시작"))
        #expect(phase(["status": "running", "now": "자료 읽는 중"]) == .working(now: "자료 읽는 중"))
        #expect(phase(["status": "running", "waiting": true, "now": "명령 실행"]) == .asking)
        #expect(phase(["status": "failed", "error": "파일을 열지 못했어요"]) == .failed(why: "파일을 열지 못했어요"))
        #expect(phase(["status": "done", "waiting": true]) == .done)
        #expect(phase(["status": "canceled"]) == .canceled)
    }

    @Test func a_reason_to_wait_wins_over_a_step_left_open() {
        let json: JSON = ["status": "queued", "wait_why": "사용량이 돌아오면 시작", "plan": [["t": "읽기", "s": "c"]]]
        #expect(phase(json) == .waiting(why: "사용량이 돌아오면 시작"))
        #expect(phase(["status": "queued", "plan": [["t": "읽기", "s": "c"]]]) == .working(now: "읽기"))
    }

    @Test func steps_say_who_and_how_hard() throws {
        let job = try #require(
            Job([
                "id": 4, "title": "정리", "status": "running", "topic": "여행",
                "plan": [
                    ["t": "자료 모으기", "s": "d", "engine": "gemini", "effort": "low"],
                    ["t": "글 쓰기", "s": "c", "engine": "claude", "model": "claude-opus-5-6", "effort": "최대", "followup": true],
                    ["t": "검토", "s": "w", "who": "Codex"],
                    ["s": "w"],
                ],
            ]))
        #expect(job.steps.map(\.state) == [.done, .now, .ahead])
        #expect(job.steps.map(\.worker?.ai) == [.gemini, .claude, .codex])
        #expect(job.steps[1].worker?.line == "Opus · 최대")
        #expect(job.steps.map(\.round) == [0, 1, 0])
        #expect(job.at == 1)
        #expect(Set(job.steps.map(\.id)).count == 3)
        #expect(job.project == "여행")
    }

    @Test func a_model_keeps_its_own_name_where_there_is_room() {
        #expect(Worker(["engine": "codex", "model_label": "gpt-6-astra", "effort": "high"])?.label == "GPT-6-astra")
        // 앞에 붙은 AI 이름은 색 점이 이미 말한다
        #expect(Worker(["engine": "gemini", "model_label": "Gemini Carbon"])?.label == "Carbon")
        #expect(Worker(["engine": "claude", "model": "claude"])?.label == nil)
    }

    @Test func work_that_has_not_started_is_not_running() throws {
        let queued = try #require(Item.Work(["id": 3, "title": "지도", "status": "queued"]))
        let running = try #require(Item.Work(["id": 4, "title": "지도", "status": "running"]))
        #expect(queued.isQueued && queued.phase == .working)
        #expect(!running.isQueued)
        // 스레드의 줄은 걸음(step)으로 온다
        let waiting = try #require(Item.Run(["job": 5, "t": "지도", "s": "w"]))
        let going = try #require(Item.Run(["job": 6, "t": "지도", "s": "r"]))
        let asking = try #require(Item.Run(["job": 7, "t": "지도", "s": "w", "waits": true]))
        #expect(waiting.isQueued && !going.isQueued && !asking.isQueued)
    }

    @Test func a_person_is_never_taken_for_an_ai() {
        #expect(Worker(["who": "me"]) == nil)
        #expect(Worker(["who": "plop"]) == nil)
        #expect(Worker(["engine": "my-own-model"])?.ai == .local)
    }

    @Test func a_large_job_shows_its_missions_as_steps() throws {
        let job = try #require(
            Job(["id": 9, "kind": "project", "status": "running", "missions": [["id": 10, "title": "앞부분", "s": "f", "error": "끊김"], ["id": 11, "title": "뒷부분", "s": "c"]]]))
        #expect(job.isLarge)
        #expect(job.steps.map(\.job) == [10, 11])
        #expect(job.steps[0].state == .failed && job.steps[0].error == "끊김")
    }
}

@Suite struct AskTests {
    private func ask(_ json: JSON) throws -> Ask {
        var all = json.fields
        all["id"] = 3
        return try #require(Ask(.object(all)))
    }

    @Test func each_kind_of_card_has_its_own_buttons() throws {
        #expect(try ask(["kind": "명령", "title": "실행할까요?"]).choices.map(\.label) == ["거절", "허용"])
        #expect(try ask(["kind": "명령", "remember": true]).choices.map(\.answer) == [.deny, .allow(.once), .allow(.asTold)])
        #expect(try ask(["kind": "파일", "remember": true, "can_always": true]).choices.map(\.label) == ["거절", "늘 허용", "이번만"])
        #expect(try ask(["kind": "올리기"]).choices.map(\.label) == ["나중에", "올리기"])
        #expect(try ask(["kind": "키"]).choices.map(\.answer) == [.deny, .allow(.always), .allow(.job), .allow(.once)])
        #expect(try ask(["kind": "명령", "mac": true]).choices.isEmpty)
        #expect(try ask(["kind": "고르기"]).choices.isEmpty)
    }

    @Test func every_card_with_buttons_has_exactly_one_main_button() throws {
        for kind in ["명령", "올리기", "키", "시작 전", "중요한 작업"] {
            #expect(try ask(["kind": .string(kind)]).choices.filter(\.isMain).count == 1, "\(kind)")
        }
    }

    @Test func a_plan_that_strays_from_the_request_puts_stopping_first() throws {
        let near = try ask(["kind": "시작 전", "yes_label": "시작", "no_label": "그만", "side": ["near": true, "text": "가까워요"]])
        #expect(near.choices.last?.answer == .allow(.asTold))
        let far = try ask(["kind": "시작 전", "side": ["near": false, "text": "부탁과 달라요"]])
        #expect(far.choices.last?.answer == .deny && far.choices.last?.isMain == true)
    }

    @Test func an_answer_carries_only_what_it_means() {
        func body(_ answer: Ask.Answer) -> JSON? { API.answer(ask: 3, answer).body.flatMap { JSON(reading: $0) } }
        #expect(API.answer(ask: 3, .deny).path == "/ask/3")
        #expect(body(.deny) == ["allow": false])
        #expect(body(.allow(.asTold)) == ["allow": true])
        #expect(body(.allow(.once)) == ["allow": true, "scope": "once"])
        #expect(body(.allow(.job)) == ["allow": true, "scope": "job"])
        #expect(body(.pick(2)) == ["pick": 2])
        #expect(body(.words("둘 다")) == ["text": "둘 다"])
    }
}

@Suite struct TurnTests {
    private func chat(_ id: Int, need: JSON? = nil, phase: String = "run") throws -> Chat {
        try #require(Chat(["id": .int(id), "title": "스레드", "phase": .string(phase), "need": need ?? .null]))
    }
    private func ask(_ id: Int, job: Int? = nil, thread: Int? = nil) throws -> Ask {
        try #require(Ask(["id": .int(id), "kind": "명령", "job": JSON(job).isNull ? .null : ["id": JSON(job)], "thread": JSON(thread)]))
    }

    @Test func one_question_is_counted_once() throws {
        let threads = [try chat(1, need: ["kind": "ask", "text": "실행할까요?", "ref": "ask:7", "acts": []]), try chat(2)]
        let turns = Turn.all(mine: threads, asks: [try ask(7, job: 5), try ask(9, job: 6)], news: [])
        #expect(turns.map(\.id) == ["ask:7", "ask:9"] && turns.map(\.thread) == [1, nil])
    }

    @Test func questions_come_first_then_threads_then_the_newest_message() throws {
        let threads = [try chat(1, need: ["kind": "check", "text": "봐 주세요", "ref": "mine:m3", "acts": []]), try chat(3, phase: "me")]
        let news = try [(4, "2026-10-14"), (5, "2026-10-15")].map { id, day in
            try #require(News(["id": .int(id), "text": "좋아요?", "status": "waiting", "day": .string(day), "at": "09:00"]))
        }
        let turns = Turn.all(mine: threads, asks: [try ask(8, thread: 2), try ask(7, thread: 1)], news: news)
        #expect(turns.map(\.id) == ["ask:8", "ask:7", "mine:m3", "thread:3", "msg:5", "msg:4"] && turns.map(\.thread) == [2, 1, 1, 3, nil, nil])
    }

    @Test func only_messages_that_wait_are_my_turn() throws {
        let waits = try #require(News(["id": 4, "text": "몇 시가 좋아요?", "status": "waiting"]))
        let told = try #require(News(["id": 5, "text": "끝났어요", "unread": true]))
        #expect(Turn.all(mine: [], asks: [], news: [waits, told]).map(\.id) == ["msg:4"])
    }

    @Test func the_dot_means_the_same_everywhere() throws {
        #expect(Mark(phase: "me") == .mine && Mark(phase: "run") == .working && Mark(phase: "new") == .fresh)
        #expect(Mark(phase: "wait") == .rest && Mark(phase: "later") == .rest && Mark(phase: nil) == .rest)
        #expect(try chat(1, need: ["text": "골라 주세요"]).mark == .mine)
    }
}

@Suite struct BenchTests {
    private func row(_ id: Int, _ phase: String, at: Int = 0, project: String? = nil, pinned: Bool = false) throws -> Bench {
        try #require(
            Bench(["id": .int(id), "title": "줄", "phase": .string(phase), "updated": .int(1_700_000_000 + at), "project": JSON(project), "pinned": .bool(pinned)]))
    }

    @Test func the_order_is_pinned_then_urgent_then_new() throws {
        let rows = [
            try row(1, "done", at: 9), try row(2, "run"), try row(3, "me"), try row(4, "new"), try row(5, "later"), try row(6, "done", pinned: true),
            try row(7, "run", at: 5), try row(8, "wait"),
        ]
        #expect(rows.sorted(by: Bench.before).map(\.id) == [6, 3, 7, 2, 4, 8, 1, 5])
    }

    @Test func rows_with_the_same_time_never_swap() throws {
        let rows = [try row(1, "done"), try row(2, "done"), try row(3, "done")]
        #expect(rows.sorted(by: Bench.before).map(\.id) == [3, 2, 1])
        #expect(rows.reversed().sorted(by: Bench.before).map(\.id) == [3, 2, 1])
    }

    @Test func piles_follow_the_chosen_group() throws {
        let rows = [try row(1, "done"), try row(2, "run", project: "여행"), try row(3, "me", project: "글"), try row(4, "me")]
        #expect(Bench.piles(rows, by: .none).map { $0.rows.map(\.id) } == [[4, 3, 2, 1]])
        #expect(Bench.piles(rows, by: .project).map(\.name) == ["글", "여행", "프로젝트 없음"])
        #expect(Bench.piles(rows, by: .phase).map(\.name) == ["내 차례", "하는 중", "끝남"])
        #expect(Bench.piles([], by: .none).isEmpty)
    }
}
