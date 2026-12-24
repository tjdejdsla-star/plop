import Foundation
import PlopData
import PlopStore
import Testing
@testable import PlopGlance

@Suite struct GlanceTests {
    @Test func a_running_thread_shows_its_steps_and_what_it_is_doing() throws {
        let glance = Glance(world(running: [thread(17, job: 20, plan: ["d", "d", "c", "w"])], jobs: [["id": 20, "title": "숙소 찾기", "status": "running", "now": "후기를 읽고 있어요"]]))
        let work = try #require(glance.works.first)
        #expect(work.done == 2 && work.steps.count == 4 && work.now == "후기를 읽고 있어요")
        #expect(work.place?.absoluteString == "plop://thread/17" && work.share == 0.625)
        #expect(glance.nexts.isEmpty)
    }

    @Test func a_thread_that_waits_its_turn_is_next_not_now() {
        let glance = Glance(world(running: [thread(33, job: 35, plan: ["w", "w"])], jobs: [["id": 35, "title": "지도", "status": "queued", "wait_why": "먼저 할 일이 끝나면 시작"]]))
        #expect(glance.works.isEmpty && glance.nexts.count == 1)
    }

    @Test func a_thread_held_by_my_answer_comes_first() throws {
        var all = world(running: [thread(17, job: 20, plan: ["d", "c"])], jobs: [["id": 20, "title": "가", "status": "running"]])
        var held = thread(18, job: 21, plan: ["d", "m"]).fields
        held["need"] = ["kind": "ask", "text": "해도 될까요?", "ref": "ask:5", "acts": []]
        all.pending = JSON.array([.object(held)]).all()
        let glance = Glance(all)
        #expect(glance.stuck?.id == "thread.18" && glance.now?.id == "thread.18" && glance.queue.map(\.id) == ["thread.17"])
    }

    @Test func work_without_steps_still_says_how_far_it_is() throws {
        let glance = Glance(world(jobs: [["id": 20, "title": "가", "status": "running"], ["id": 21, "title": "나", "status": "queued"], ["id": 22, "title": "다", "status": "failed"]]))
        #expect(glance.works.first?.share == 0.55 && glance.nexts.first?.share == 0.08 && glance.failed == 1)
    }

    @Test func a_plain_question_can_be_answered_from_the_widget_weak_to_strong() throws {
        let glance = Glance(world(asks: [ask(11, "명령", ["allow", "deny", "once"])]))
        let mine = try #require(glance.asks.first)
        #expect(mine.acts.map(\.id) == ["deny", "once", "allow"] && mine.acts.last?.call.path == "/ask/11")
    }

    @Test func only_refusing_is_not_a_choice() throws {
        #expect(try #require(Glance(world(asks: [ask(11, "명령", ["deny"])])).asks.first).acts.isEmpty)
    }

    @Test func a_number_stays_with_its_word() {
        #expect("3박 4일이 나왔어요".bound == "3\u{2060}박 4\u{2060}일이 나왔어요" && "가나 12 다".bound == "가나 12 다")
    }

    @Test(arguments: ["올리기", "키", "중요한 작업", "고르기"]) func a_weighty_question_must_be_opened(kind: String) throws {
        let glance = Glance(world(asks: [ask(3, kind, ["allow", "deny"])]))
        #expect(try #require(glance.asks.first).acts.isEmpty)
    }

    @Test func words_that_change_every_second_do_not_wake_the_widget() {
        let first = Glance(world(running: [thread(17, job: 20, plan: ["d", "c"])], jobs: [["id": 20, "title": "가", "status": "running", "now": "하나"]]))
        let second = Glance(world(running: [thread(17, job: 20, plan: ["d", "c"])], jobs: [["id": 20, "title": "가", "status": "running", "now": "둘"]]))
        let third = Glance(world(running: [thread(17, job: 20, plan: ["d", "d"])], jobs: [["id": 20, "title": "가", "status": "running", "now": "둘"]]))
        #expect(first.looks(like: second) && !second.looks(like: third))
    }

    @Test func what_is_written_is_read_back() throws {
        let root = URL.temporaryDirectory.appending(path: UUID().uuidString)
        defer { Kept.erase(in: root) }
        var kept = Kept(Glance(world(asks: [ask(11, "명령", ["allow", "deny"])])))
        kept.slip = Kept.Slip(ask: "ask:11", line: "까닭", at: .init(timeIntervalSince1970: 1))
        kept.write(in: root)
        #expect(Kept.read(in: root)?.glance.asks == kept.glance.asks && Kept.read(in: root)?.slip == kept.slip)
    }
}

@Suite struct AnswerTests {
    @Test func an_answer_is_sent_once_and_the_question_leaves() async throws {
        let (root, fake) = try desk()
        #expect(await Answer("ask:11", "once").give(in: root) { Errand(Computer(id: "a", name: "가"), over: fake) } == .done)
        let posts = fake.calls(.post)
        #expect(posts.count == 1 && posts[0].path == "/ask/11" && JSON(reading: posts[0].body ?? Data())?["scope"].text == "once")
        #expect(Kept.read(in: root)?.glance.asks.isEmpty == true)
    }

    @Test func a_refused_answer_stays_with_the_reason() async throws {
        let (root, fake) = try desk()
        fake.refuse("/ask/11", 409, "이미 답했거나 없는 확인이에요.")
        #expect(await Answer("ask:11", "deny").give(in: root) { Errand(Computer(id: "a", name: "가"), over: fake) } == .failed("이미 답했거나 없는 확인이에요."))
        let kept = try #require(Kept.read(in: root))
        #expect(kept.glance.asks.count == 1 && kept.slip?.line == "이미 답했거나 없는 확인이에요.")
    }

    @Test func a_question_that_is_gone_is_not_answered() async throws {
        let (root, fake) = try desk()
        _ = await Answer("ask:99", "allow").give(in: root) { Errand(Computer(id: "a", name: "가"), over: fake) }
        #expect(fake.calls(.post).isEmpty)
    }

    private func desk() throws -> (URL, FakeTransport) {
        let root = URL.temporaryDirectory.appending(path: UUID().uuidString)
        Kept(Glance(world(asks: [ask(11, "명령", ["allow", "deny", "once"])]))).write(in: root)
        return (root, FakeTransport(state: [:], answers: ["/ask/11": ["ok": true]]))
    }
}

@Suite struct FreshTests {
    @Test func a_phone_with_no_computer_says_so() async {
        let kept = await Kept.fresh(in: URL.temporaryDirectory.appending(path: UUID().uuidString)) { () throws(Errand.Trouble) in throw .alone }
        #expect(kept.trouble == .alone)
    }

    @Test func an_unreachable_computer_leaves_the_last_look() async {
        let root = URL.temporaryDirectory.appending(path: UUID().uuidString)
        var old = Glance(world(asks: [ask(11, "명령", ["allow"])]))
        old.at = .now.addingTimeInterval(-3600)
        Kept(old).write(in: root)
        let fake = FakeTransport()
        fake.setAway(true)
        let kept = await Kept.fresh(in: root) { Errand(Computer(id: "a", name: "가"), over: fake) }
        #expect(kept.trouble == .away && kept.glance.asks.count == 1)
    }

    @Test func a_note_the_app_just_wrote_is_not_asked_again() async {
        let root = URL.temporaryDirectory.appending(path: UUID().uuidString)
        Kept(Glance(world(asks: [ask(11, "명령", ["allow"])]))).write(in: root)
        let fake = FakeTransport()
        let kept = await Kept.fresh(in: root) { Errand(Computer(id: "a", name: "가"), over: fake) }
        #expect(kept.glance.asks.count == 1 && fake.calls().isEmpty)
    }
}

// MARK: 지어낸 것

func world(running: [JSON] = [], jobs: [JSON] = [], asks: [JSON] = []) -> World {
    var world = World()
    world.running = JSON.array(running).all()
    world.jobs = JSON.array(jobs).all()
    world.asks = JSON.array(asks).all()
    return world
}

func thread(_ id: Int, job: Int, plan: [String]) -> JSON {
    let steps = plan.enumerated().map { JSON.object(["t": .string("걸음 \($0.offset)"), "s": .string($0.element)]) }
    let state = plan.contains("c") ? "r" : "w"
    return ["id": .int(id), "title": "스레드", "phase": "run", "now": "후기를 읽고 있어요", "steps": [["t": "일", "s": .string(state), "job": .int(job), "plan": .array(steps)]]]
}

func ask(_ id: Int, _ kind: String, _ acts: [String]) -> JSON {
    let buttons = acts.map { act -> JSON in
        let body: JSON = act == "once" ? ["allow": true, "scope": "once"] : ["allow": .bool(act == "allow")]
        return ["id": .string(act), "label": .string(act), "call": ["path": .string("/ask/\(id)"), "body": body]]
    }
    return ["id": .int(id), "kind": .string(kind), "title": "해도 될까요?", "card": ["kind": "ask", "text": "해도 될까요?", "ref": .string("ask:\(id)"), "acts": .array(buttons)]]
}
