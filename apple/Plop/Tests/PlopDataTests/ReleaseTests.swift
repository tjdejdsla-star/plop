import Foundation
import Testing
@testable import PlopData

@Suite struct ReleaseTests {
    private let digest = "sha256:" + String(repeating: "a", count: 64)

    private func posted(_ name: String, pre: Bool = false, digest: String? = nil, state: String = "uploaded", draft: Bool = false) -> JSON {
        [
            "draft": .bool(draft), "prerelease": .bool(pre), "body": "고친 것들", "published_at": "2026-10-10T01:00:00Z",
            "assets": [["name": .string(name), "state": .string(state), "size": 10, "browser_download_url": .string("https://example.com/\(name)"), "digest": .string(digest ?? self.digest)]],
        ]
    }

    @Test func a_preview_comes_before_the_full_one_and_ten_after_nine() {
        let rising = ["1.17.0-preview.9", "1.17.0-preview.10", "1.17.0", "1.17.1-beta", "1.17.1", "2.0.0"].map(Version.init)
        #expect(rising == rising.shuffled().sorted())
        #expect(Version("v3.0.0") > Version("2.9.12") && Version("3.0") == Version("3.0") && !(Version("3.0.0") < Version("3.0.0")))
        #expect(Version("3.1.0-preview.2").isPreview && !Version("3.1.0").isPreview)
    }

    @Test func the_highest_mac_file_is_chosen_whatever_the_order() throws {
        let all: JSON = [posted("plop-3.1.0.dmg"), posted("plop-3.2.0.dmg"), posted("plop-3.1.9.dmg"), posted("plop-9.0.0-setup.exe"), posted("plop-4.0.0-preview.1.dmg", pre: true)]
        let new = try #require(Release.newest(in: all, takesPreview: false))
        #expect(new.version == Version("3.2.0") && new.digest.count == 64 && new.size == 10 && new.at != nil)
        #expect(Release.newest(in: all, takesPreview: true)?.version == Version("4.0.0-preview.1"))
    }

    @Test func what_cannot_be_checked_is_not_offered() {
        #expect(Release.newest(in: [posted("plop-3.1.0.dmg", digest: "")], takesPreview: true) == nil)
        #expect(Release.newest(in: [posted("plop-3.1.0.dmg", state: "starter")], takesPreview: true) == nil)
        #expect(Release.newest(in: [posted("plop-3.1.0.dmg", draft: true)], takesPreview: true) == nil)
        #expect(Release.newest(in: [posted("other-3.1.0.dmg")], takesPreview: true) == nil && Release.newest(in: .null, takesPreview: true) == nil)
    }

    @Test func a_new_one_goes_on_by_itself_only_at_night_when_nothing_runs() throws {
        let new = try #require(Release.newest(in: [posted("plop-3.1.0.dmg")], takesPreview: false))
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        let night = try #require(try? Date("2026-10-14T03:00:00Z", strategy: .iso8601)), day = night + 9 * 3600
        let plan = UpdatePlan()
        func due(_ plan: UpdatePlan, _ now: Date, busy: Bool = false, shunned: Set<String> = []) -> Bool {
            plan.isDue(new, now: now, calendar: calendar, isBusy: busy, shunned: shunned)
        }
        #expect(due(plan, night))
        #expect(!due(plan, day) && !due(plan, night, busy: true) && !due(plan, night, shunned: ["3.1.0"]))
        #expect(!due(UpdatePlan(isAuto: false), night))
        #expect(!due(plan, night - 3 * 86_400), "나온 지 이틀이 안 됐다")
    }
}
