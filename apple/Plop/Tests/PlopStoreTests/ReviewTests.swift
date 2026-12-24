import Foundation
import PlopData
import Synchronization
import Testing
@testable import PlopStore

/// 바뀐 것 살피기: 줄 메모, 하나만 되돌리기, 겹친 자리, PR.
@Suite struct ReviewTests {
    private static let pull: JSON = [
        "number": 12, "title": "큰 글씨에서도 안 잘리게", "url": "https://github.com/demo/app/pull/12", "state": "open", "checks": "fail", "say": "검사 1개 실패 · 댓글 2개",
        "repo": "demo/app", "branch": "plop-4", "base": "main", "behind": true, "auto": ["merge": false, "fix": true],
        "jobs": [["name": "build", "state": "pass"], ["name": "test", "state": "fail", "url": "https://github.com/demo/app/runs/1"]],
    ]

    private static let remarks: JSON = [
        "comments": [
            ["kind": "line", "id": "line:9001", "who": "reviewer", "body": "넉넉할까요?", "path": "style.css", "line": 24, "hunk": "@@ -1 +1 @@\n+a"],
            ["kind": "line", "id": "line:9002", "reply_to": 9001, "who": "me", "body": "네", "path": "style.css", "line": 24],
            ["kind": "review", "id": "r1", "who": "reviewer", "body": "", "state": "commented"],
            ["kind": "review", "id": "r2", "who": "reviewer", "body": "", "state": "approved", "taken": 1_792_000_000],
        ]
    ]

    private func open<T>(_ answers: [String: JSON], _ shelf: (Plop) -> Shelf<T>) async throws -> (Plop, FakeTransport, Shelf<T>, Task<Void, Never>) {
        let (plop, fake) = try await joined([:], answers: answers)
        let mine = shelf(plop)
        let watching = Task { await mine.watch() }
        try await until("온다") { mine.value != nil }
        return (plop, fake, mine, watching)
    }

    @Test func a_pull_says_its_checks_and_what_is_next() async throws {
        let (plop, fake, pulls, watching) = try await open(["/site/4/pr": ["prs": [Self.pull]]]) { $0.work.pulls(job: 4) }
        defer { watching.cancel() }
        let pull = try #require(pulls.value?.first)
        #expect(pull.id == 12 && pull.checks == .fail && pull.isBehind && pull.fixes && !pull.merges)
        #expect(pull.jobs.map(\.name) == ["build", "test"] && pull.jobs.map(\.state) == [.pass, .fail])
        #expect(pull.line == "검사 1개 실패 · 댓글 2개" && pull.branch == "plop-4" && pull.base == "main")
        // 스위치는 누르자마자 바뀐다
        plop.setPull(job: 4, merges: true)
        #expect(pulls.value?.first?.merges == true && pulls.value?.first?.fixes == true)
        try await until("켠 것만 보낸다") { fake.calls(.post).contains { $0.path == "/site/4/pr/auto" } }
        let sent = body(fake.calls(.post).last { $0.path == "/site/4/pr/auto" })
        #expect(sent["merge"] == true && sent["fix"] == .null)
    }

    /// 화면은 값을 먼저 읽고 조금 뒤에 붙는다. 그 사이 아무도 들고 있지 않아도 같은 선반이어야 새 값이 왔을 때 다시 그린다.
    @Test func what_was_read_before_watching_is_redrawn() async throws {
        let (plop, _) = try await joined([:], answers: ["/site/4/pr": ["prs": [Self.pull]]])
        let isRedrawn = Mutex(false)
        withObservationTracking { _ = plop.work.pulls(job: 4).value } onChange: { isRedrawn.withLock { $0 = true } }
        let watching = Task { await plop.work.pulls(job: 4).watch() }
        defer { watching.cancel() }
        try await until("먼저 읽은 화면이 안다") { isRedrawn.withLock { $0 } }
    }

    @Test func remarks_keep_replies_and_drop_empty_ones() async throws {
        let (plop, fake, remarks, watching) = try await open(["/site/4/pr/comments": Self.remarks]) { $0.work.remarks(job: 4) }
        defer { watching.cancel() }
        let all = try #require(remarks.value)
        #expect(all.map(\.id) == ["line:9001", "line:9002", "r2"], "말도 뜻도 없는 검토는 버린다")
        #expect(all[0].number == 9001 && all[1].parent == 9001 && all[2].isTaken)
        plop.take(job: 4, remarks: [all[0]])
        #expect(remarks.value?.first?.isTaken == true)
        plop.comment(job: 4, "네, 그대로예요", on: all[0])
        try await until("둘 다 간다") { fake.calls(.post).count { $0.path.hasPrefix("/site/4/pr/") } == 2 }
        #expect(body(fake.calls(.post).first { $0.path == "/site/4/pr/take" })["ids"].texts == ["line:9001"])
        #expect(body(fake.calls(.post).first { $0.path == "/site/4/pr/comment" })["reply"].int == 9001)
    }

    @Test func merging_asks_before_showing_the_mail() async throws {
        let (plop, fake) = try await joined([:], answers: ["/site/4/pr/merge": ["ok": true, "ask": "커밋에 메일이 그대로 남아요. 합칠까요?"]])
        #expect(await plop.mergePull(job: 4) == "커밋에 메일이 그대로 남아요. 합칠까요?")
        #expect(body(fake.calls(.post).last)["mail"] == false)
        fake.answer("/site/4/pr/merge", ["ok": true, "say": "PR #12 합쳤어요."])
        #expect(await plop.mergePull(job: 4, showsMail: true) == nil)
        #expect(plop.word?.text == "PR #12 합쳤어요.")
    }

    @Test func a_note_stays_by_its_line_until_sent() async throws {
        let kept: JSON = ["notes": [["id": 3, "at": ["kind": "line", "path": "a.css", "line": 7, "quote": "color: red;"], "say": "파랗게", "state": "open"]]]
        let (plop, fake, notes, watching) = try await open(["/jobs/4/notes": kept]) { $0.work.notes(job: 4) }
        defer { watching.cancel() }
        #expect(notes.value?.first?.quote == "color: red;")
        plop.note(job: 4, path: "a.css", line: 9, quote: "b", "크게")
        #expect(notes.value?.map(\.text) == ["파랗게", "크게"], "답을 기다리지 않고 보인다")
        plop.sendNotes(job: 4)
        try await until("모아서 보낸다") { fake.calls(.post).contains { $0.path == "/jobs/4/notes/send" } }
    }

    @Test func undoing_one_part_sends_where_it_is() async throws {
        let (plop, fake) = try await joined([:], answers: ["/site/4/revert-file": ["ok": true]])
        plop.undo(job: 4, file: "a.css", spot: .init(old: 3, new: 5))
        try await until("간다") { fake.calls(.post).contains { $0.path == "/site/4/revert-file" } }
        let sent = body(fake.calls(.post).last { $0.path == "/site/4/revert-file" })
        #expect(sent["path"].text == "a.css" && sent["hunk"]["old"].int == 3 && sent["hunk"]["new"].int == 5)
    }

    @Test func overlap_keeps_both_sides_and_empty_lines() async throws {
        let answer: JSON = ["code": "clash", "line": "같은 곳을 바꿨어요.", "files": [["site": "app", "path": "a/b.css", "spots": [["line": 12, "origin": ["x", ""], "job": []]]]]]
        let (_, _, overlap, watching) = try await open(["/site/4/clash": answer]) { $0.work.overlap(job: 4) }
        defer { watching.cancel() }
        let file = try #require(overlap.value?.files.first)
        #expect(file.name == "b.css" && file.spots.first?.origin == ["x", ""] && file.spots.first?.job.isEmpty == true)
        #expect(overlap.value?.isUnsaved == false)
    }
}
