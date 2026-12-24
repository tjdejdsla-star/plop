import Foundation
import PlopData
import Testing
@testable import PlopStore

private let rows: JSON = [
    "items": [
        ["id": 1, "title": "표지 그리기", "project": "소식지", "phase": "me", "updated": 300],
        ["id": 2, "title": "표지 그리기", "project": "소식지", "phase": "done", "updated": 200],
        ["id": 3, "title": "표지 그리기", "project": "여행", "phase": "done", "updated": 100],
        ["id": 4, "title": "숙소 찾기", "project": "여행", "phase": "working", "updated": 50],
        ["id": 5, "title": "장보기", "phase": "done", "updated": 10],
    ]
]

@Suite struct BoardTests {
    private func board() async throws -> (Plop, Board) {
        let (plop, _) = try await joined([:], answers: ["/workbench": rows])
        plop.threads.bench.refresh()
        try await until("줄이 온다") { plop.threads.bench.value?.count == 5 }
        plop.threads.board.group = .none
        plop.threads.board.showAll()
        return (plop, plop.threads.board)
    }

    @Test func a_room_gets_only_its_own_threads() async throws {
        let (_, board) = try await board()
        #expect(board.rooms["소식지"]?.map(\.id) == [1, 2])
        #expect(Set(board.rooms["여행"]?.map(\.id) ?? []) == [3, 4])
        #expect(board.rooms["없는 것"] == nil)
    }

    @Test func the_same_name_is_told_apart_only_inside_one_project() async throws {
        let (_, board) = try await board()
        #expect(board.twins == [1, 2])
    }

    @Test func the_keys_walk_the_rows_in_sight_and_come_around() async throws {
        let (_, board) = try await board()
        let ids = board.piles.flatMap(\.rows).map(\.id)
        #expect(board.step(from: nil) == ids.first)
        #expect(board.step(from: ids[0]) == ids[1])
        #expect(board.step(from: ids.last) == ids.first)
        #expect(board.step(from: ids[0], by: -1) == ids.last)
        board.word = "숙소"
        #expect(board.step(from: 1) == 4)
    }

    @Test func searching_by_first_consonants_finds_the_row() async throws {
        let (_, board) = try await board()
        board.word = "ㅊㄱ"
        #expect(board.piles.flatMap(\.rows).map(\.id) == [4])
        board.word = "없는 말"
        #expect(board.piles.isEmpty)
    }
}

@Suite struct SearchTests {
    private let plopFinds: JSON = [
        "where": "plop",
        "items": [["id": 7, "title": "숙소 견적", "summary": "세 곳을 견줬어요", "thread": 4, "project": "제주 사흘", "ai": "codex", "model": "GPT-5.6"]],
        "talk": [["id": 31, "text": "숙소는 역에서 가까운 데로", "thread": 4]],
        "notes": [["id": 9, "kind": "memo", "title": "숙소 고를 때", "memo": ["id": 9, "title": "숙소 고를 때", "kind": "youtube"]]],
    ]

    @Test func near_things_show_at_once_and_the_rest_follow() async throws {
        let (plop, fake) = try await joined([:], answers: ["/workbench": rows, "/find": plopFinds, "/chats": ["items": []]])
        plop.threads.bench.refresh()
        try await until("줄이 온다") { plop.threads.bench.value != nil }
        plop.search.text = "숙소"
        #expect(plop.search.near.threads.map(\.id) == [4])
        #expect(plop.search.isLooking && fake.calls(.get).allSatisfy { !$0.path.hasPrefix("/find") })
        try await until("찾아 온다") { !plop.search.isLooking }
        let talk = try #require(plop.search.results.first { $0.kind == .talk })
        #expect(talk.thread == 4 && talk.talk == 31)
        let work = try #require(plop.search.results.first { $0.job == 7 })
        #expect(plop.search.results.contains { $0.memo == 9 && $0.note?.kind == .youtube } && work.project == "제주 사흘" && work.worker?.codex == "GPT-5.6")
    }

    @Test func a_feature_of_mine_is_found_by_its_name() async throws {
        let mine: JSON = ["addons": [["id": "a1", "name": "장보기 정리", "about": "살 것을 모아요"], ["id": "a2", "name": "장보기 도우미", "builtin": true]]]
        let (plop, _) = try await joined([:], answers: ["/addons": mine, "/find": ["items": []], "/chats": ["items": []]])
        plop.auto.addons.refresh()
        try await until("기능이 온다") { plop.auto.addons.value != nil }
        plop.search.text = "장보기"
        #expect(plop.search.near.addons.map(\.id) == ["a1"])
    }

    @Test func a_list_that_comes_late_is_searched_again() async throws {
        let (plop, _) = try await joined([:], answers: ["/workbench": rows, "/find": ["items": []], "/chats": ["items": []]])
        plop.search.text = "장보기"
        #expect(plop.search.near.isEmpty)
        plop.threads.bench.refresh()
        try await until("줄이 온다") { plop.threads.bench.value != nil }
        plop.search.renew()
        #expect(plop.search.near.threads.map(\.id) == [5])
    }

    @Test func clearing_the_words_looks_everywhere_again() async throws {
        let (plop, _) = try await joined([:])
        plop.search.text = "표지"
        plop.search.place = .file
        plop.search.text = "표"
        #expect(plop.search.place == .file)
        plop.search.text = ""
        #expect(plop.search.place == nil)
    }

    @Test func recent_words_are_kept_newest_first_without_repeats() async throws {
        let kept = try #require(UserDefaults(suiteName: "plop-search-tests"))
        kept.removePersistentDomain(forName: "plop-search-tests")
        let fake = FakeTransport(state: [:], answers: ["/find": ["items": []], "/chats": ["items": []]])
        let search = Search(Wire(fake), Search.Lists(threads: { [] }, projects: { [] }, memos: { [] }, addons: { [] }), kept: kept)
        for word in ["표지", "숙소", "표지", "ㄱ"] {
            search.text = word
            search.keep()
        }
        #expect(search.recent == ["표지", "숙소"])
        search.forget()
        #expect(search.recent.isEmpty && kept.stringArray(forKey: "search.recent") == nil)
    }
}

@Suite struct TreeTests {
    private let top: JSON = [
        "path": "", "items": [["name": "글", "dir": true], ["name": ".env", "locked": true], ["name": "README.md"]],
    ]

    private func tree() async throws -> (Plop, FakeTransport, Tree) {
        let (plop, fake) = try await joined([:], answers: ["/files": top])
        let tree = plop.files.tree("project:여행")
        await tree.load()
        return (plop, fake, tree)
    }

    @Test func a_folder_opens_in_place_and_closes_again() async throws {
        let (_, fake, tree) = try await tree()
        #expect(tree.rows.map(\.name) == ["글", ".env", "README.md"] && !tree.isLoading)
        #expect(tree.has("README.md") && !tree.has("CLAUDE.md"))
        fake.answer("/files", ["path": "글", "items": [["name": "초안.md"]]])
        tree.toggle(tree.rows[0])
        try await until("펴진다") { tree.rows.count == 4 }
        #expect(tree.rows[1].path == "글/초안.md" && tree.rows[1].depth == 1)
        tree.toggle(tree.rows[0])
        #expect(tree.rows.count == 3)
    }

    @Test func a_deleted_file_leaves_at_once_and_comes_back_when_undone() async throws {
        let (plop, fake, tree) = try await tree()
        let file = try #require(tree.rows.last)
        plop.trash(file, in: tree)
        #expect(!tree.rows.contains(file) && plop.word?.kind == .undo)
        plop.undo()
        #expect(tree.rows.contains(file))
        #expect(fake.calls(.post).isEmpty)
    }
}

@Suite struct FileWalkTests {
    private let top: JSON = ["path": "", "items": [["name": "글", "dir": true], ["name": "표.csv", "size": 44]], "more": 3]

    private func walk() async throws -> (Plop, FakeTransport, FileWalk) {
        let (plop, fake) = try await joined([:], answers: ["/files": top])
        let walk = plop.files.walk(in: "thread:12")
        walk.start()
        try await until("뿌리가 온다") { walk.place != nil && !walk.isLoading }
        return (plop, fake, walk)
    }

    @Test func it_goes_in_and_comes_back_up_in_the_same_place() async throws {
        let (plop, fake, walk) = try await walk()
        let folder: Folder? = if case .folder(let folder) = walk.place { folder } else { nil }
        #expect(folder?.entries.map(\.size) == [0, 44] && folder?.more == 3 && walk.path.isEmpty)
        fake.answer("/files/read", ["path": "글/초안.md", "text": "하나\n둘", "kind": "text", "etag": "a"])
        walk.open("글/초안.md", isFolder: false, line: 2)
        try await until("파일이 열린다") { walk.page?.text == "하나\n둘" }
        #expect(walk.path == "글/초안.md" && walk.line == 2 && plop.files.walk(in: "thread:12") === walk)
        walk.up()
        try await until("윗 폴더로 온다") { walk.path == "글" }
        #expect(walk.page == nil)
    }

    @Test func leaving_the_search_returns_to_what_was_open() async throws {
        let (_, fake, walk) = try await walk()
        fake.answer("/files/search", ["hits": [["path": "글/초안.md", "line": 7, "text": " 합계 "]], "partial": true])
        walk.search()
        walk.word = "합계"
        walk.look()
        try await until("찾는다") { walk.found != nil }
        #expect(walk.found?.lines.map(\.line) == [7] && walk.found?.isCut == true)
        walk.search()
        #expect(!walk.isSearching && walk.word.isEmpty && walk.found == nil)
        try await until("보던 데로 온다") { !walk.isLoading }
        #expect(walk.path.isEmpty && !walk.isLost)
    }

    @Test func a_place_that_cannot_be_read_says_so_and_keeps_the_way_back() async throws {
        let (_, fake, walk) = try await walk()
        fake.refuse("/files", 403, "폴더를 읽지 못했어요.")
        walk.open("글")
        try await until("못 읽었다") { walk.isLost }
        #expect(walk.path.isEmpty)
        fake.allow("/files")
        walk.open()
        try await until("다시 읽는다") { !walk.isLoading }
        #expect(!walk.isLost && walk.place != nil)
    }
}

@Suite struct PaperTests {
    private let page: JSON = ["path": "글/초안.md", "text": "처음", "kind": "text", "etag": "a"]

    private func paper() async throws -> (FakeTransport, Paper) {
        let (plop, fake) = try await joined([:], answers: ["/files/read": page, "/files/write": ["etag": "b"]])
        let paper = plop.files.paper("글/초안.md", in: "여행")
        await paper.load()
        paper.edit()
        return (fake, paper)
    }

    @Test func writing_sends_the_ticket_it_read_with() async throws {
        let (fake, paper) = try await paper()
        #expect(!paper.isChanged)
        paper.text = "고친 글"
        #expect(paper.isChanged)
        #expect(await paper.save() == nil)
        let sent = body(fake.calls(.post).last)
        #expect(sent["etag"].text == "a" && sent["text"].text == "고친 글" && sent["where"].text == "project:여행")
        #expect(!paper.isEditing && paper.page?.text == "고친 글" && paper.page?.tag == "b")
    }

    @Test func a_file_changed_elsewhere_is_never_covered_without_asking() async throws {
        let (fake, paper) = try await paper()
        paper.text = "고친 글"
        fake.refuse("/files/write", 409, "다른 데서 먼저 고쳤어요.")
        #expect(await paper.save() == nil)
        #expect(paper.isBehind && paper.isEditing && paper.text == "고친 글")
        fake.allow("/files/write")
        fake.answer("/files/read", ["path": "글/초안.md", "text": "남이 고친 글", "kind": "text", "etag": "c"])
        #expect(await paper.save(over: true) == nil)
        #expect(body(fake.calls(.post).last)["etag"].text == "c")
        #expect(!paper.isBehind && paper.page?.text == "고친 글")
    }

    @Test func what_i_was_writing_survives_leaving_the_screen() async throws {
        let (plop, _) = try await joined([:], answers: ["/files/read": page])
        let first = plop.files.paper("글/초안.md", in: "여행")
        await first.load()
        first.edit()
        first.text = "쓰다 만 글"
        _ = plop.files.paper("다른 것.md", in: "여행")
        let again = plop.files.paper("글/초안.md", in: "여행")
        await again.load()
        #expect(again === first && again.text == "쓰다 만 글")
    }
}

@Suite struct RoomTests {
    @Test func a_new_project_is_made_and_tied_to_its_folder() async throws {
        let (plop, fake) = try await joined([:])
        #expect(await plop.start(project: "여행", about: "가을", on: .folder("/tmp/a")))
        let sent = fake.calls(.post)
        #expect(sent.first?.path == "/projects" && body(sent.first)["name"].text == "여행")
        #expect(sent.last?.path.hasSuffix("/folders") == true && body(sent.last)["add"].text == "/tmp/a")
    }

    @Test func deleting_a_project_takes_its_threads_along() async throws {
        let rows: JSON = [
            "items": [
                ["id": 1, "title": "숙소 찾기", "project": "여행", "phase": "run", "updated": 2],
                ["id": 2, "title": "표지", "project": "소식지", "phase": "done", "updated": 1],
            ]
        ]
        let (plop, fake) = try await joined([:], answers: ["/workbench": rows])
        plop.threads.bench.refresh()
        try await until("줄이 온다") { plop.threads.bench.value?.count == 2 }
        plop.delete(project: "여행")
        #expect(plop.threads.bench.value?.map(\.id) == [2])
        #expect(plop.word?.kind == .undo && plop.word?.text == "프로젝트를 삭제했어요")
        plop.undo()
        #expect(plop.threads.bench.value?.count == 2 && fake.calls(.post).isEmpty)
        plop.delete(project: "여행")
        await plop.commit()
        let sent = fake.calls(.post).last
        #expect(sent?.path == "/projects/delete" && !body(sent)["force"].on)
    }

    @Test func deleting_a_project_first_learns_what_is_inside() async throws {
        let (plop, fake) = try await joined([:], answers: ["/projects/delete-info": ["busy": 1, "waiting": 2, "threads": 3, "can_close": false]])
        let busy = try #require(await plop.block(project: "여행"))
        #expect(!busy.canClose && busy.working == 1 && busy.waiting == 2 && busy.threads == 3)
        plop.delete(project: "여행", force: true)
        await plop.commit()
        let sent = fake.calls(.post).last
        #expect(sent?.path == "/projects/delete" && body(sent)["force"].on)
    }

    @Test func a_name_that_is_taken_makes_nothing_more() async throws {
        let (plop, fake) = try await joined([:])
        fake.refuse("/projects", 409, "같은 이름이 있어요.")
        #expect(await !plop.start(project: "여행", on: .folder("/tmp/a")))
        #expect(fake.calls(.post).count == 1 && plop.word?.text == "같은 이름이 있어요.")
    }

    @Test func a_memory_page_changed_elsewhere_is_refused_with_its_reason() async throws {
        let (plop, fake) = try await joined([:])
        let sheet = try #require(Sheet(["id": "p1", "title": "여행", "text": "처음", "ver": "1"]))
        fake.refuse("/memory/p1", 409, "먼저 바뀌었어요.")
        await #expect(throws: Fault.refused(status: 409, say: "먼저 바뀌었어요.")) { try await plop.revise(sheet: sheet, "고친 것") }
    }
}
