import Foundation
import PlopData

extension Plop {
    // MARK: 스레드

    /// 고정, 이름, 프로젝트처럼 작업실과 프로젝트 카드와 열린 스레드가 함께 보이는 것을 바꾼다.
    private func change(
        _ thread: Int, _ call: Call, saying: String? = nil, undo: Call? = nil, row: @escaping (inout Bench) -> Void, card: @escaping (inout Chat) -> Void
    ) {
        let covers = [
            threads.bench.cover { rows in
                if let i = rows.firstIndex(where: { $0.id == thread }) { row(&rows[i]) }
            },
            threads.recent.cover { chats in
                if let i = chats.firstIndex(where: { $0.id == thread }) { card(&chats[i]) }
            },
            projects.cards.cover { projects in
                for p in projects.indices {
                    guard let i = projects[p].threads.firstIndex(where: { $0.id == thread }) else { continue }
                    projects[p].threads[i].project = projects[p].name
                    card(&projects[p].threads[i])
                    // 옮겨 간 스레드는 이 카드의 것이 아니다
                    if projects[p].threads[i].project != projects[p].name { projects[p].threads.remove(at: i) }
                }
            },
            threads.cover(thread, card),
        ]
        act(call, saying: saying, undo: undo, refresh: { [weak self] in self?.threads.refresh(thread) }) { echo in covers.forEach { $0(echo != nil) } }
    }

    /// 목록이 보이지 않는 데서도 고정하므로 말로 알린다.
    public func pin(thread: Int, _ on: Bool) {
        change(
            thread, API.pin(thread: thread, on), saying: on ? say("맨 위에 고정했어요") : say("고정을 풀었어요"), row: { $0.isPinned = on },
            card: { $0.isPinned = on })
    }

    public func rename(thread: Int, _ title: String) {
        let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { return }
        change(thread, API.rename(thread: thread, title), row: { $0.title = title }, card: { $0.title = title })
    }

    /// 옮긴 것은 보던 목록에서 사라진다. 어디로 갔는지 말하고, 하나면 되돌릴 수 있게 한다.
    public func move(threads ids: [Int], to project: String?) {
        let place = (project ?? say("그 밖의 일")).josa("으로", "로", rieul: "로")
        guard ids.count == 1, let thread = ids.first else {
            for id in ids { move(id, to: project) }
            return remark(say("스레드 \(ids.count)개를 \(place) 옮겼어요"))
        }
        let row = threads.bench.value?.first { $0.id == thread }, chat = threads.open(thread).chat
        let title = row?.title ?? chat?.title ?? "", short = title.count > 14 ? String(title.prefix(14)) + "…" : title
        let words = say("‘\(short)’\(title.particle("을", "를")) \(place) 옮겼어요")
        move(thread, to: project, saying: words, undo: API.move(thread: thread, to: row?.project ?? chat?.project))
    }

    private func move(_ thread: Int, to project: String?, saying: String? = nil, undo: Call? = nil) {
        change(
            thread, API.move(thread: thread, to: project), saying: saying, undo: undo, row: { $0.project = project }, card: { $0.project = project })
    }

    public func note(thread: Int, _ text: String) {
        change(thread, API.note(thread: thread, text), row: { $0.note = text.isEmpty ? nil : text }, card: { $0.note = text.isEmpty ? nil : text })
    }

    /// 결과를 봤다. 열 때마다 불러도 볼 것이 없었으면 보내지 않는다.
    public func seen(thread: Int) {
        // 작업실을 아직 못 가져왔으면 볼 것이 있었는지 모른다. 그때는 한 번만 알린다
        let isFresh = threads.bench.value?.contains { $0.id == thread && $0.phase == .fresh } ?? threads.told.insert(thread).inserted
        guard isFresh || threads.isFresh(thread) else { return }
        change(
            thread, API.seen(thread: thread), row: { if $0.phase == .fresh { $0.phase = .done } }, card: { if $0.mark == .fresh { $0.mark = .rest } })
        work.inbox.cover { $0.results.removeAll { $0.chat?.id == thread } }(true)
    }

    /// 나중에 보기. `until` 이 nil 이면 도로 지금.
    public func later(thread: Int, until: Date?) {
        act(
            API.later(thread: thread, until: until),
            guess { world in
                if until != nil { world.pending.removeAll { $0.id == thread } }
            },
            threads.cover(thread) { $0.later = until }, threads.bench.cover { _ in }, work.inbox.cover { _ in })
    }

    public func archive(threads ids: [Int]) {
        hide(ids, ids.count == 1 ? say("보관했어요") : say("\(ids.count)개를 보관했어요"), API.all(.archive, threads: ids))
    }

    public func unarchive(threads ids: [Int]) {
        let covers = [threads.archived.cover { rows in rows.removeAll { ids.contains($0.id) } }, threads.bench.cover { _ in }]
        act(API.all(.unarchive, threads: ids), saying: say("꺼냈어요")) { echo in covers.forEach { $0(echo != nil) } }
    }

    /// 하던 일이 있는 스레드 하나는 `force` 로 멈추고 지운다.
    public func delete(threads ids: [Int], force: Bool = false) {
        // 되돌리면 다음에 열 때 다시 남는다
        for id in ids { threads.keep.save(id, nil) }
        let call = if force, ids.count == 1 { API.delete(thread: ids[0], force: true) } else { API.all(.delete, threads: ids) }
        hide(ids, ids.count == 1 ? say("스레드를 삭제했어요") : say("스레드 \(ids.count)개를 삭제했어요"), call)
    }

    private func hide(_ ids: [Int], _ text: String, _ call: Call) {
        guard !ids.isEmpty else { return }
        let gone = Set(ids)
        later(
            text, call,
            threads.bench.cover { rows in rows.removeAll { gone.contains($0.id) } },
            threads.archived.cover { rows in rows.removeAll { gone.contains($0.id) } },
            projects.cards.cover { projects in
                for i in projects.indices { projects[i].threads.removeAll { gone.contains($0.id) } }
            },
            work.inbox.cover { inbox in
                inbox.results.removeAll { $0.chat.map { gone.contains($0.id) } ?? false }
                inbox.later.removeAll { gone.contains($0.id) }
            },
            guess { world in
                world.pending.removeAll { gone.contains($0.id) }
                world.running.removeAll { gone.contains($0.id) }
            })
    }

    /// 여기서부터 다시 말하기. 쓰는 칸에 다시 넣을 말을 돌려준다.
    public func rewind(thread: Int, to talk: Int) async -> String? {
        guard let back = await get(API.rewind(thread: thread, talk: talk)) else { return nil }
        threads.refresh(thread)
        if let line = back.line { tell(line) }
        return back.text
    }

    // MARK: 지운 것

    public func restore(_ row: Trash.Row) {
        let call: Call? =
            switch row.kind {
            case .project: API.restore(project: row.key)
            case .thread: Int(row.key).map { API.restore(thread: $0) }
            case .memo: Int(row.key).map { API.memo($0, .undelete) }
            case .addon: API.addon(row.key, .restore)
            }
        guard let call else { return }
        let done =
            switch row.kind {
            case .project: say("프로젝트를 복구했어요")
            case .thread: say("스레드를 복구했어요")
            case .memo, .addon: say("되살렸어요")
            }
        // 돌아온 것이 보일 목록들은 본체가 받은 뒤에 다시 묻는다
        act(
            call, done: done, threads.trash.cover { trash in trash.rows.removeAll { $0.id == row.id } }, threads.bench.cover { _ in },
            projects.cards.cover { _ in }, memos.page.cover { _ in }, auto.addons.cover { _ in })
    }

    /// 되돌릴 수 없다. 화면이 그 자리에서 한 번 더 물은 뒤에만 부른다.
    public func emptyTrash() { act(API.emptyTrash, done: say("완전히 지웠어요"), threads.trash.cover { $0.rows = [] }) }

    // MARK: 프로젝트

    @discardableResult
    public func add(project: String, about: String? = nil) -> Task<Bool, Never> {
        act(
            API.add(project: project, about: about),
            projects.cards.cover { rows in
                guard !rows.contains(where: { $0.name == project }), let new = Project(["name": .string(project), "about": JSON(about)]) else {
                    return
                }
                rows.insert(new, at: 0)
            })
    }

    private func change(project: String, _ call: Call, _ edit: @escaping (inout Project) -> Void) {
        act(
            call,
            projects.cards.cover { rows in
                if let i = rows.firstIndex(where: { $0.name == project }) { edit(&rows[i]) }
            })
    }

    public func rename(project: String, to name: String) {
        let covers = [
            projects.cards.cover { rows in
                if let i = rows.firstIndex(where: { $0.name == project }) { rows[i].name = name }
            },
            threads.bench.cover { rows in
                for i in rows.indices where rows[i].project == project { rows[i].project = name }
            },
        ]
        act(API.rename(project: project, to: name), saying: say("이름을 \(name)(으)로 바꿨어요")) { echo in covers.forEach { $0(echo != nil) } }
    }

    public func pin(project: String, _ on: Bool) { change(project: project, API.pin(project: project, on)) { $0.isPinned = on } }

    /// 지우기 앞에 무엇이 함께 가는지. 닿지 못하면 nil.
    public func block(project: String) async -> Busy? { try? await wire.ask(API.block(project: project)) }
    public func block(thread: Int) async -> Busy? { try? await wire.ask(API.block(thread: thread)) }

    /// 프로젝트를 지우면 그 스레드도 함께 지워진다. 하던 일이 있으면 `force` 로 멈추고 지운다.
    public func delete(project: String, force: Bool = false) {
        later(
            say("프로젝트를 삭제했어요"), API.delete(project: project, force: force),
            projects.cards.cover { rows in rows.removeAll { $0.name == project } },
            threads.bench.cover { rows in rows.removeAll { $0.project == project } })
    }

    // MARK: 메모

    public func press(memo: Int, _ act: API.MemoAct) {
        let call = API.memo(memo, act)
        switch act {
        case .delete: delete(memos: [memo])
        case .fold: fold(memos: [memo])
        case .unfold: change(memo, call, Self.onMac(say("다시 담았어요"))) { $0.state = .kept }
        case .unremind: change(memo, call, Self.onMac(say("알림을 취소했어요"))) { $0.reminder = nil }
        case .later: change(memo, call, Self.onMac(say("나중에 다시 꺼낼게요"))) { $0.state = .kept }
        case .seen: change(memo, call) { $0.isFresh = false }
        case .relook: change(memo, call, say("다시 볼게요")) { $0.state = .reading }
        case .unapply: change(memo, call, Self.onMac(say("되돌렸어요"))) { $0.state = .kept }
        default: change(memo, call) { _ in }
        }
    }

    public func pin(memo: Int, _ on: Bool) { change(memo, API.pin(memo: memo, on)) { $0.isPinned = on } }
    public func rename(memo: Int, _ title: String) { change(memo, API.rename(memo: memo, title)) { $0.title = title } }
    public func write(memo: Int, _ text: String) { change(memo, API.write(memo: memo, text)) { ($0.note, $0.said) = (text, text) } }

    /// saying 이 있으면 본체의 말 대신 그것을 말한다.
    func change(_ memo: Int, _ call: Call, _ saying: String? = nil, _ edit: @escaping (inout Memo) -> Void) {
        let page = memos.page.cover { page in
            if let i = page.items.firstIndex(where: { $0.id == memo }) { edit(&page.items[i]) }
        }
        let open = memos.cover(memo, edit)
        act(call, saying: saying, isSeen: saying != nil) { echo in
            page(echo != nil)
            open(echo != nil)
        }
    }

    /// 메모에 말을 걸거나, 메모로 일을 시작하거나, 다시 알려 달라고 한다. 답으로 온 메모를 그대로 보인다.
    public func tell(memo query: Query<Memo>, saying: String? = nil) {
        Task {
            guard let new = await get(query) else { return }
            memos.arrive(new)
            if let saying { tell(saying) }
        }
    }

    public func add(memo text: String, url: URL? = nil, files: [Line.Attachment] = []) async -> Memo? {
        guard let new = await get(API.add(memo: text, url: url, files: files)) else { return nil }
        memos.arrive(new)
        return new
    }

    public func press(tip: Int, _ act: API.TipAct) {
        self.act(
            API.tip(tip, act),
            memos.tips.cover { page in
                guard [.hide, .keep, .later].contains(act), let i = page.fresh.firstIndex(where: { $0.id == tip }) else { return }
                let gone = page.fresh.remove(at: i)
                if act == .keep { page.kept.insert(gone, at: 0) }
            })
    }

    public func apply(tip: Int, words: String? = nil) { act(API.apply(tip: tip, words: words), memos.tips.cover { _ in }) }
}
