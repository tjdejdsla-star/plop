import Foundation
import PlopData
import PlopDesign
import Testing
@testable import PlopScreens

@Suite struct UsageSeatTests {
    private let usage = Usage([
        "enginesWeek": ["gemini": ["runs": 11], "codex": ["runs": 4]],
        "plans": [
            ["ai": "codex", "name": "Codex", "kind": "sub", "windows": [["name": "5시간", "pct": 22], ["name": "이번 주", "pct": 58]]],
            ["ai": "gemini", "name": "Gemini", "kind": "sub", "windows": [["name": "이번 주", "pct": 37], ["name": "이번 주", "pct": 90, "group": "큰 것"]]],
            ["ai": "claude", "name": "Claude", "kind": "sub", "windows": [["name": "5시간", "pct": 34], ["name": "이번 주", "pct": 81]]],
            ["ai": "local", "name": "로컬 모델", "kind": "local"],
        ],
    ])

    @Test func claude_comes_first_and_the_rest_by_how_much_they_did() throws {
        let seats = UsageSeat.all(try #require(usage), [], nil)
        #expect(seats.map(\.id) == ["claude", "gemini", "codex"])
        #expect(seats[0].bars.map(\.name) == ["이번 주", "5시간"])
        #expect(seats[1].bars.map(\.name) == (isMac ? ["이번 주"] : ["이번 주", "큰 것"]))
    }

    @Test func the_ai_that_hit_its_limit_says_when_it_is_back() throws {
        let limit = try #require(Limit(["key": "cool:gemini:pro:1", "text": "쉬어요", "until": 1_798_031_400, "by_label": "Claude"]))
        let usage = try #require(usage)
        let seats = UsageSeat.all(usage, [], limit)
        #expect(limit.isHit && seats.compactMap(\.rest) == [limit.full] && seats[1].rest == limit.full)
        #expect(limit.full.hasSuffix("쯤 풀려요 · 그동안 Claude 가 대신 해요"))
        let near = try #require(Limit(["key": "near:week:1", "text": "Claude 이번 주 한도를 80% 썼어요"]))
        #expect(!near.isHit && near.engine == "claude" && UsageSeat.all(usage, [], near).allSatisfy { $0.rest == nil })
    }

    @Test func the_drawer_says_when_a_resting_ai_is_back() throws {
        let usage = Usage(["plans": [
            ["ai": "claude", "name": "Claude", "kind": "sub", "cool": "2099-01-01T18:29+09:00", "windows": [["name": "이번 주", "pct": 81]]],
            ["ai": "my-key", "name": "내 키", "kind": "key", "tokens": 120_000],
        ]])
        let lines = try #require(DrawerUse(usage)?.lines)
        #expect(lines.map(\.share) == [1, nil] && lines[0].value == nil && lines[0].label.hasSuffix("에 새로"))
        #expect(lines[1].label.hasPrefix("이번 달 12"))
    }
}
