import Foundation
import PlopData
import Testing
@testable import PlopStore

@Suite struct ChimeTests {
    private func ring(_ kind: String, _ title: String = "표 만들기", _ text: String = "", _ extra: JSON) throws -> Ring {
        try #require(Ring(["kind": .string(kind), "title": .string(title), "text": .string(text), "extra": extra]))
    }

    private func ask(_ id: Int = 12, _ more: [String: JSON] = [:]) throws -> Ring {
        var extra: [String: JSON] = ["id": .int(id), "level": 1, "open": .string("ask:\(id)"), "nid": .string("ask-\(id)"), "say": "폴더를 지워요", "kind": "명령"]
        extra.merge(more) { $1 }
        return try ring("ask", "사진 고르기", "rm -rf /tmp/a", .object(extra))
    }

    private func done(_ id: Int, thread: Int? = nil) throws -> Ring {
        try ring("done", "일 \(id)", "다 했어요", ["id": .int(id), "level": 4, "open": .string("done:\(id)"), "nid": .string("done-\(id)"), "thread": JSON(thread)])
    }

    private func notice(_ more: [String: JSON] = [:]) throws -> Notice { try #require(Notice(.object(more))) }

    @Test func an_ask_can_be_answered_in_place_and_never_shows_the_command() throws {
        var bell = Bell()
        let chime = try #require(bell.ring(try ask(), try notice(), .init())?.chime)
        #expect(chime.name == "ask-12" && chime.buttons == .ask && chime.pops && chime.sound == "plop-bell-1.caf")
        #expect(chime.title == "내 차례예요" && chime.under == "사진 고르기" && chime.text == "폴더를 지워요")
        #expect(chime.info["askID"] == "12" && chime.info["open"] == "ask:12")
        #expect(bell.ring(try ask(13, ["two": true]), nil, .init())?.chime.buttons == .two)
    }

    @Test func what_must_be_looked_at_or_done_here_has_no_buttons() throws {
        var bell = Bell()
        #expect(bell.ring(try ask(1, ["kind": "올리기"]), nil, .init())?.chime.buttons == nil)
        #expect(bell.ring(try ask(2, ["mac": true]), nil, .init())?.chime.buttons == nil)
    }

    @Test func words_that_wait_can_be_answered_and_what_is_due_can_wait_ten_minutes() throws {
        var bell = Bell()
        let asked = try #require(bell.ring(try ring("msg", "일기 봇", "몇 시에 쓸까요?", ["id": 5, "level": 1, "kind": "ask", "waiting": true]), nil, .init())?.chime)
        #expect(asked.buttons == .reply && asked.under == "내 차례예요" && asked.pile == "agent-일기 봇" && asked.info["msgID"] == "5")
        let due = try #require(bell.ring(try ring("msg", "할 일", "장보기", ["id": 6, "level": 2, "kind": "alert", "open": "mine:m3"]), nil, .init())?.chime)
        #expect(due.buttons == .remind && due.under == "주의" && due.sound == "plop-bell-2.caf")
    }

    @Test func behind_the_lock_only_that_something_came_is_told() throws {
        var bell = Bell()
        let hides = try notice(["hide": true])
        let locked = try #require(bell.ring(try ask(), hides, .init(isLocked: true))?.chime)
        #expect(locked.under.isEmpty && !locked.text.contains("폴더") && locked.buttons == nil && locked.info["open"] == "ask:12")
        #expect(bell.ring(try ask(), hides, .init(isLocked: false))?.chime.under == "사진 고르기")
    }

    @Test func the_night_is_quiet_but_my_turn_still_rings() throws {
        var bell = Bell()
        let night = try notice(["quiet": true])
        let end = try #require(bell.ring(try done(1), night, .init())?.chime)
        #expect(!end.pops && end.sound == nil, "쌓기만 한다")
        #expect(bell.ring(try ask(), night, .init())?.chime.pops == true)
    }

    @Test func what_is_on_the_screen_is_not_told_again() throws {
        var bell = Bell()
        #expect(bell.ring(try done(1, thread: 3), nil, .init(isWatching: true, thread: 3)) == nil)
        #expect(bell.ring(try done(2, thread: 4), try notice(["done": "away"]), .init(isWatching: true, thread: 3))?.chime.pops == false)
        #expect(bell.ring(try done(3, thread: 4), try notice(["done": "always"]), .init(isWatching: true, thread: 3))?.chime.pops == true)
        #expect(bell.ring(try ring("done", "", "", ["quick": true, "id": 9]), nil, .init()) == nil)
        #expect(bell.ring(try ring("clear", "", "", ["nids": ["ask-1"]]), nil, .init()) == nil)
    }

    @Test func muted_places_pile_up_silently_except_my_turn() throws {
        var bell = Bell()
        let muted = try notice(["mute": ["threads": [3], "projects": ["여행"]]])
        #expect(bell.ring(try done(1, thread: 3), muted, .init())?.chime.pops == false)
        #expect(bell.ring(try done(2, thread: 5), muted, .init(project: "여행"))?.chime.pops == false)
        #expect(bell.ring(try ask(4, ["thread": 3]), muted, .init())?.chime.pops == true)
    }

    @Test func many_ends_at_once_become_one() throws {
        var bell = Bell()
        let start = Date(timeIntervalSince1970: 1_000_000)
        #expect(bell.ring(try done(1), nil, .init(now: start))?.also == [])
        #expect(bell.ring(try done(2), nil, .init(now: start + 30))?.also == [])
        let third = try #require(bell.ring(try done(3), nil, .init(now: start + 60)))
        #expect(third.chime.title == "끝난 일 3개" && third.chime.text == "일 1 · 일 2 · 일 3" && third.chime.name == Bell.batchName && third.chime.buttons == nil)
        #expect(third.also == ["done-1", "done-2", "done-3"])
        #expect(bell.ring(try done(4), nil, .init(now: start + 400))?.chime.title == "끝났어요")
    }

    @Test func sound_follows_the_setting() throws {
        var bell = Bell()
        #expect(bell.ring(try done(1), try notice(["sound": "ask"]), .init())?.chime.sound == nil)
        #expect(bell.ring(try ask(), try notice(["sound": "ask"]), .init())?.chime.sound != nil)
        #expect(bell.ring(try ask(), try notice(["sound": "off"]), .init())?.chime.sound == nil)
    }

    @Test func an_answer_from_a_notice_tells_how_it_went() async throws {
        let (plop, fake) = try await joined(["asks": [["id": 7, "kind": "명령", "job": ["id": 1]]]])
        #expect(await plop.answer(ask: 7, .allow(.once)) == .done && plop.work.count == 0)
        #expect(body(fake.calls(.post).last)["scope"] == "once")
        fake.refuse("/ask/8", 409, "이미 답했거나 없는 확인이에요.")
        #expect(await plop.answer(ask: 8, .deny) == .late)
        fake.setAway(true)
        guard case .failed = await plop.answer(ask: 9, .deny) else { return #expect(Bool(false)) }
    }
}

@Suite struct GlanceTests {
    private func glance(turns: Int = 0, _ running: [JSON] = []) -> Glance { Glance(running: running.all(), turns: turns, isPaused: false) }

    private let two: JSON = ["id": 4, "title": "초대장", "phase": "run", "now": "문구를 다듬는 중", "steps": [["t": "모으기", "s": "d"], ["t": "다듬기", "s": "c"], ["t": "보내기", "s": "w"]]]

    @Test func the_sign_says_my_turn_first_then_the_step() {
        #expect(glance().sign == nil)
        #expect(glance([two]).sign == "2/3" && glance([two]).going.first?.now == "문구를 다듬는 중")
        #expect(glance([["id": 5, "title": "표", "phase": "run"]]).sign == "하는 중")
        #expect(glance(turns: 2, [two]).sign == "2")
    }

    @Test func the_islet_shows_the_end_for_a_moment_and_then_goes() {
        var islet = Islet()
        let start = Date(timeIntervalSince1970: 0)
        islet.see(glance(), now: start)
        #expect(islet.face == .none)
        islet.see(glance([two]), now: start)
        #expect(islet.face == .going(glance([two]).going[0]))
        islet.see(glance(), now: start + 1)
        #expect(islet.face == .ended("초대장") && islet.ends == start + 1 + Islet.after)
        islet.see(glance(), now: start + 3)
        #expect(islet.face == .ended("초대장"))
        islet.see(glance(), now: start + 8)
        #expect(islet.face == .none)
    }

    @Test func hiding_lasts_until_something_changes() {
        var islet = Islet()
        islet.see(glance([two]), now: .now)
        islet.hide()
        islet.see(glance([two]), now: .now)
        #expect(islet.face == .none)
        islet.see(glance(turns: 1, [two]), now: .now)
        #expect(islet.face == .turns(1))
    }
}

private extension [JSON] {
    func all() -> [Chat] { compactMap(Chat.init) }
}
