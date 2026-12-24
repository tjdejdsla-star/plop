import Foundation
import PlopData

/// 대화 안에서 하는 일: 되돌리기, 갈라 보기, 멈추기, 과정 보기, 쓰는 동안 고르기.
extension Plop {
    /// 화면이 방금 한 일을 한 마디로 알린다("복사했어요").
    public func remark(_ words: String) { tell(words) }

    // MARK: 스레드

    public func unseen(thread: Int) {
        act(
            API.all(.unseen, threads: [thread]),
            threads.bench.cover { rows in
                if let i = rows.firstIndex(where: { $0.id == thread }), rows[i].phase == .done { rows[i].phase = .fresh }
            },
            work.inbox.cover { _ in })
        // 목록 밖에서 누르면 달라지는 것이 보이지 않는다
        remark(say("안 읽음으로 했어요"))
    }

    /// 이 말부터 다시 말하기. 그 뒤의 것은 보관한 스레드로 옮겨 두고, 쓰는 칸에 다시 넣을 말을 돌려준다.
    public func rewind(thread: Int, to said: Item.Said) async -> String? {
        if let talk = said.id { return await rewind(thread: thread, to: talk) }
        guard let job = said.job, let back = await get(API.rewind(thread: thread, ask: job)) else { return nil }
        threads.refresh(thread)
        if let line = back.line { tell(line) }
        return back.text ?? said.text
    }

    /// 앞의 흐름을 들고 새 스레드에서 다르게 해 본다. 새 스레드의 번호.
    public func fork(thread: Int, after job: Int?, _ words: String) async -> Int? {
        await get(API.fork(thread: thread, after: job, words))
    }

    public func goal(thread: Int) async -> String { (try? await wire.ask(API.goal(thread: thread))) ?? "" }
    public func set(goal: String, thread: Int) { act(API.set(goal: goal, thread: thread)) }

    // MARK: 일

    public func first(job: Int) { act(API.first(job: job)) }

    /// 결과를 볼 수 있는 링크.
    public func link(job: Int, days: Int = 7) async -> URL? { await get(API.link(job: job, days: days)) }

    /// 그 일을 맡은 AI 와 터미널에서 이어 한다. 새 터미널의 이름.
    public func terminal(job: Int) async -> String? {
        let new = await get(API.terminal(job: job))
        files.terminals.touch()
        return new
    }

    public func trail(job: Int) async throws(Fault) -> Trail { try await wire.ask(API.trail(job: job)) }
    public func output(job: Int, at index: Int) async -> String? { await get(API.output(job: job, at: index)) }

    // MARK: 쓰는 동안

    /// `@` 로 가리킬 것들. 없거나 닿지 않으면 비어 있다.
    public func mentions(_ word: String) async -> [Hit] { (try? await wire.ask(API.mention(word))) ?? [] }
    /// `/` 로 부르는 자주 쓰는 말들.
    public func phrases(_ word: String, project: String?) async -> [Hit] { (try? await wire.ask(API.slash(word, project: project))) ?? [] }
    public func folders(_ words: String, project: String?, thread: Int?) async -> [WorkFolder] {
        (try? await wire.ask(API.folders(words, project: project, thread: thread))) ?? []
    }
    /// 폴더 찾기. 컴퓨터에 닿지 않으면 nil. 보내려는 말에 딱 맞는 것이 없으면 아는 폴더를 모두 보인다.
    public func search(folder words: String, said: String, project: String?, thread: Int?, again: Bool) async -> FolderSearch? {
        func ask(_ browses: Bool) async -> FolderSearch? {
            try? await wire.ask(API.search(folder: words, said: said, project: project, thread: thread, browses: browses, again: again))
        }
        if words.isEmpty, !again, !said.isEmpty || project != nil || thread != nil, let found = await ask(false), !found.folders.isEmpty || found.isKept { return found }
        return await ask(true)
    }
    public func remember(folder: WorkFolder?, as alias: String) async throws(Fault) { _ = try await wire.tell(API.remember(folder: folder, as: alias)) }
    public func starts() async -> [Start] { (try? await wire.ask(API.starts)) ?? [] }
}

extension OpenChat {
    /// 이 스레드를 글 하나로(마크다운).
    public var script: String {
        var out = ["# \(chat?.title ?? "")"]
        for item in items {
            switch item {
            case .day(let day): out.append("## \(day)")
            case .said(let said) where said.isMine:
                out.append([said.quote.map { "> \($0)" }, "**\(say("나"))**: \(said.text)"].compactMap(\.self).joined(separator: "\n\n"))
            case .said(let said): out.append("**\(said.worker?.ai.name ?? "plop")**: \(said.text)")
            case .answered(let given): out.append("- \(given.question) → \(given.answer ?? "")")
            case .result(let finish): out.append(finish.script)
            default: break
            }
        }
        return out.joined(separator: "\n\n") + "\n"
    }

    /// 이 답 앞에 내가 한 말. 다시 답하게 할 때 쓴다.
    public func asked(before id: Item.ID) -> Item.Said? {
        guard let i = items.firstIndex(where: { $0.id == id }) else { return nil }
        return items[..<i].last { $0.said?.isMine == true }?.said
    }

    /// 이 답 뒤에 처음으로 내가 한 말. 거기서부터 거두면 이 답까지가 남는다.
    public func asked(after id: Item.ID) -> Item.Said? {
        guard let i = items.firstIndex(where: { $0.id == id }) else { return nil }
        return items[(i + 1)...].first { $0.said?.isMine == true }?.said
    }

    /// 그 줄보다 앞에서 한 마지막 일.
    public func job(before id: Item.ID) -> Int? {
        guard let i = items.firstIndex(where: { $0.id == id }) else { return nil }
        return items[..<i].last { $0.job != nil }?.job
    }

    public func job(at id: Item.ID) -> Int? { items.first { $0.id == id }?.job ?? job(before: id) }

    /// 이 스레드의 마지막 결과를 낸 일.
    public var lastJob: Int? { items.last { if case .result = $0 { true } else { false } }?.job }
}

private extension Finish {
    var script: String {
        let changes = changes.map { pair in "- " + [pair.before, pair.after].compactMap(\.self).joined(separator: " → ") }
        return ([[title.map { "### \($0)" }, head].compactMap(\.self).joined(separator: "\n\n")] + changes).joined(separator: "\n")
    }
}
