import Foundation

// MARK: - 바뀐 것 살펴보기

extension API {
    /// 바뀐 것을 쉬운 말로 적어 달라고 한다. 적은 것은 `changes(job:)` 의 답에 붙어 온다.
    public static func describe(job: Int, again: Bool) -> Call { post("/jobs/\(job)/explain", ["fresh": .bool(again)], patience: 120) }

    /// 바뀐 그림의 앞과 뒤.
    public static func picture(job: Int, site: String?, path: String, isBefore: Bool) -> Media? {
        Media(get("/jobs/\(job)/diff/img", ["path": path, "site": site, "side": isBefore ? "before" : "after"]).path)
    }

    /// 파일 하나, `spot` 이 있으면 그 덩이만 되돌린다.
    public static func undo(job: Int, file: String, spot: Taken.Spot?) -> Call {
        var body: JSON = ["path": .string(file), "confirm": true]
        if let spot { body = ["path": .string(file), "confirm": true, "hunk": ["old": .int(spot.old), "new": .int(spot.new)]] }
        return post("/site/\(job)/revert-file", body, patience: 60)
    }
    public static func putBack(job: Int, _ taken: Taken) -> Call {
        post("/site/\(job)/revert-file", ["redo": .string(taken.id), "confirm": true], patience: 60)
    }
    public static func mergeBoth(job: Int) -> Call { post("/site/\(job)/both", patience: 60) }
    /// 겹친 자리를 한쪽 것으로 정해 합친다.
    public static func resolve(job: Int, keepsOrigin: Bool) -> Call {
        post("/site/\(job)/resolve", ["choice": keepsOrigin ? "mine" : "theirs"], patience: 120)
    }
    public static func overlap(job: Int) -> Query<Overlap> { Query(get("/site/\(job)/clash")) }

    // 줄 메모
    public static func notes(job: Int) -> Query<[LineNote]> { .list(get("/jobs/\(job)/notes"), at: "notes") }
    public static func note(job: Int, path: String, line: Int, quote: String?, _ text: String) -> Call {
        post("/jobs/\(job)/notes", ["at": ["kind": "line", "path": .string(path), "line": .int(line), "quote": JSON(quote)], "say": .string(text)])
    }
    public static func change(job: Int, note: LineNote, _ text: String) -> Call {
        let at: JSON = ["kind": "line", "path": .string(note.path), "line": .int(note.line), "quote": JSON(note.quote)]
        return post("/jobs/\(job)/notes", ["id": .int(note.id), "at": at, "say": .string(text)])
    }
    public static func drop(job: Int, note: Int) -> Call { Call(.delete, "/jobs/\(job)/notes?id=\(note)") }
    public static func sendNotes(job: Int) -> Call { post("/jobs/\(job)/notes/send", patience: 40) }

    // 가지
    public static func commits(job: Int) -> Query<[Commits]> { .list(get("/site/\(job)/commits"), at: "sites") }
    public static func rename(job: Int, branch: String) -> Call { post("/site/\(job)/branch", ["name": .string(branch)]) }
    public static func rebase(job: Int, on branch: String) -> Call { post("/site/\(job)/base", ["branch": .string(branch)]) }
}

// MARK: - PR

extension API {
    public static func draft(job: Int) -> Query<PullDraft> { Query(get("/site/\(job)/pr/draft", patience: 40)) }
    public static func remarks(job: Int) -> Query<[Remark]> { .list(get("/site/\(job)/pr/comments", patience: 40), at: "comments") }
    public static func whys(job: Int) -> Query<[PullWhy]> { .list(get("/site/\(job)/pr/why", patience: 100), at: "items") }

    /// 올리기. 이미 올린 것이면 그 뒤에 더 고친 것을 올린다. `toParent` 는 옮겨 온 저장소에서 원본에 낼지.
    public static func openPull(job: Int, title: String?, text: String?, isDraft: Bool, toParent: Bool?) -> Call {
        let to = toParent.map { $0 ? "parent" : "fork" }
        let body: JSON = ["confirm": true, "title": JSON(title), "body": JSON(text), "draft": .bool(isDraft), "to": JSON(to)]
        return post("/site/\(job)/pr", body, patience: 120)
    }
    /// `showsMail` 은 합친 커밋에 계정의 메일이 적혀도 된다고 사람이 답했을 때만.
    public static func mergePull(job: Int, showsMail: Bool) -> Query<PullAnswer> {
        Query(post("/site/\(job)/pr/merge", ["confirm": true, "asks": true, "mail": .bool(showsMail)], patience: 120))
    }
    public static func closePull(job: Int) -> Call { pull(job, "close", ["confirm": true]) }
    public static func reopenPull(job: Int) -> Call { pull(job, "reopen", ["confirm": true]) }
    public static func readyPull(job: Int) -> Call { pull(job, "ready") }
    public static func revertPull(job: Int) -> Call { pull(job, "revert", ["confirm": true]) }
    public static func fixPull(job: Int) -> Call { pull(job, "fix") }
    public static func rerunPull(job: Int) -> Call { pull(job, "rerun") }
    public static func editPull(job: Int, title: String, text: String) -> Call { pull(job, "edit", ["title": .string(title), "body": .string(text)]) }
    public static func setPull(job: Int, merges: Bool? = nil, fixes: Bool? = nil) -> Call {
        pull(job, "auto", ["merge": merges.map(JSON.bool) ?? .null, "fix": fixes.map(JSON.bool) ?? .null])
    }
    /// 고른 말을 같은 일이 이어서 반영한다.
    public static func take(job: Int, remarks: [String]) -> Call { pull(job, "take", ["ids": .array(remarks.map(JSON.string))]) }
    /// `parent` 가 있으면 그 줄의 말에 답한다.
    public static func comment(job: Int, _ text: String, parent: Int?) -> Call {
        pull(job, "comment", ["confirm": true, "body": .string(text), "reply": parent.map(JSON.int) ?? .null])
    }

    private static func pull(_ job: Int, _ act: String, _ body: JSON = [:]) -> Call { post("/site/\(job)/pr/\(act)", body, patience: 120) }
}

// MARK: - GitHub 연결

extension API {
    public static let gitHubHome = Query<GitHub>(get("/gh", ["repos": "1"], patience: 40))
    public static let signInGitHub = Query<LoginCode>(post("/gh/setup", ["action": "login", "confirm": true], patience: 40))
    public static let installGitHub = post("/gh/setup", ["action": "install", "confirm": true], patience: 40)
    public static let signOutGitHub = post("/gh/setup", ["action": "logout", "confirm": true], patience: 40)
    public static func issues(pulls: Bool) -> Query<[Issue]> { .list(get("/issues", ["pr": pulls ? "1" : nil], patience: 40), at: "items") }
}
