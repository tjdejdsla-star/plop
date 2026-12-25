import Foundation
import Testing
@testable import PlopData

@Suite struct SettingShapeTests {
    @Test func windows_of_two_model_groups_do_not_share_an_id() throws {
        let usage = try #require(
            Usage([
                "plans": [
                    [
                        "ai": "gemini", "kind": "sub",
                        "windows": [
                            ["name": "5시간", "pct": 0.2, "group": "하나"], ["name": "5시간", "pct": 0.4, "group": "둘"], ["name": "이번 주", "pct": 0.1],
                        ],
                    ]
                ],
                "mine": ["say": "이번 주 맡긴 일 3개"],
            ]))
        let windows = try #require(usage.plans.first?.windows)
        #expect(windows.map(\.group) == ["하나", "둘", nil])
        #expect(Set(windows.map(\.id)).count == 3)
        #expect(usage.week == "이번 주 맡긴 일 3개" && !usage.isOff)
    }

    @Test func an_account_is_chosen_or_stands_by_but_not_both() throws {
        let rows: JSON = [
            ["name": "claude", "provider": "claude", "label": "Claude", "state": "ready", "main": true, "enabled": true, "preferred": true],
            ["name": "claude:b", "provider": "claude", "label": "둘째", "state": "login", "enabled": true, "auth": "api_key"], ["name": "x"],
        ]
        let all = rows.list.compactMap(Account.init)
        #expect(all.map(\.id) == ["claude", "claude:b"])
        #expect(all[0].isFirst && all[0].isChosen && !all[0].standsBy && all[0].state == .ready)
        #expect(!all[1].isFirst && !all[1].isChosen && all[1].standsBy && all[1].isKey && all[1].state == .signedOut)
    }

    @Test func the_same_model_at_different_efforts_is_one_part() throws {
        let spent = try #require(
            Spent([
                "total": ["runs": 6, "tokens": 100], "by_day": [["day": "2026-12-23", "runs": 6, "tokens": 100], ["day": "언제"]],
                "by_model": [
                    ["engine": "claude", "model": "claude-opus-5-6", "effort": "high", "runs": 1, "tokens": 30],
                    ["engine": "claude", "model": "claude-opus-5-6", "effort": "low", "runs": 2, "tokens": 25],
                    ["engine": "gemini", "model": "gemini-4", "runs": 3, "tokens": 45],
                ],
                "by_project": [["project": "(없음)", "runs": 4, "tokens": 60], ["project": "여행", "runs": 2, "tokens": 40]],
            ]))
        #expect(spent.runs == 6 && spent.days.count == 1)
        #expect(spent.models.map(\.runs) == [3, 3])
        #expect(spent.models.map { ($0.share * 100).rounded() } == [55, 45])
        #expect(spent.projects.map(\.name) == [nil, "여행"])
    }

    @Test func what_was_written_by_hand_does_not_say_so_on_every_line() throws {
        let me = try #require(
            AboutMe([
                "on": true, "learn": "ask", "undo": 2, "kinds": [["id": "tone", "label": "말투"], ["id": "x"]],
                "items": [
                    ["id": 1, "text": "짧게", "kind": "tone", "src": "sheet", "src_label": "한 장에서 고침", "pin": true],
                    ["id": 2, "text": "아침형", "src": "noticed", "src_label": "대화에서 알아챔"], ["id": 3],
                ],
            ]))
        #expect(me.facts.map(\.id) == [1, 2] && me.facts.map(\.source) == [nil, "대화에서 알아챔"])
        #expect(me.facts[0].isPinned && me.facts[1].kind == "etc")
        #expect(me.learning == .ask && me.forgotten == 2 && me.kinds.map(\.id) == ["tone"])
        #expect(AboutMe(["on": true]) == nil)
    }

    @Test func a_mac_that_was_never_asked_is_not_the_same_as_refused() throws {
        #expect(Access(["screen": true]) == nil)
        let access = try #require(Access(["accessibility": false, "screen": true, "files": nil, "control": ["name": "손쉬운 사용"]]))
        #expect(!access.canPress && access.canSee && access.canRead == nil && access.pressName == "손쉬운 사용")
        #expect(Access(["accessibility": true, "files": false])?.canRead == false)
    }

    @Test func a_question_to_choose_from_is_not_a_permission() {
        let ask: JSON = ["id": 1, "kind": "asked", "label": "", "what": "1. 넓은 승용차", "from": "렌터카 고르기"]
        #expect(Passed(ask) == nil)
        #expect(Passed(["id": 2, "kind": "asked", "label": "프로그램 설치", "from": "시간 고르기"])?.title == "프로그램 설치")
        #expect(Passed(["id": 3, "kind": "auto", "label": "", "from": "표 만들기"])?.title == "표 만들기")
        let ways = ["allowed", "pending", "expired"].map { Passed(["id": 4, "kind": "asked", "status": .string($0), "label": "프로그램 설치"])?.way }
        #expect(ways == [.asked, .waiting, .missed])
    }
}
