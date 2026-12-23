import Foundation
import PlopData

extension Plop {
    // MARK: 스레드

    /// 고정, 이름, 프로젝트처럼 작업실과 열린 스레드가 함께 보이는 것을 바꾼다.
    private func change(_ thread: Int, _ call: Call, row: @escaping (inout Bench) -> Void, card: @escaping (inout Chat) -> Void) {
        act(call, on: threads.bench) { rows in
            if let i = rows.firstIndex(where: { $0.id == thread }) { row(&rows[i]) }
        }
        threads.change(thread, card)
    }

    public func pin(thread: Int, _ on: Bool) {
        change(thread, API.pin(thread: thread, on), row: { $0.isPinned = on }, card: { $0.isPinned = on })
    }

    public func rename(thread: Int, _ title: String) {
        let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty else { return }
        change(thread, API.rename(thread: thread, title), row: { $0.title = title }, card: { $0.title = title })
    }

    public func move(thread: Int, to project: String?) {
        change(thread, API.move(thread: thread, to: project), row: { $0.project = project }, card: { $0.project = project })
    }

    public func note(thread: Int, _ text: String) {
        change(thread, API.note(thread: thread, text), row: { _ in }, card: { $0.note = text.isEmpty ? nil : text })
    }

    public func seen(thread: Int) {
        change(
            thread, API.seen(thread: thread), row: { if $0.phase == .fresh { $0.phase = .done } }, card: { if $0.mark == .fresh { $0.mark = .rest } })
    }

    /// 나중에 보기. `until` 이 nil 이면 도로 지금.
    public func later(thread: Int, until: Date?) {
        act(API.later(thread: thread, until: until)) { world in
            if until != nil { world.pending.removeAll { $0.id == thread } }
        }
        threads.change(thread) { $0.later = until }
        threads.bench.touch()
    }

    public func archive(threads ids: [Int]) {
        hide(ids, say(ids.count == 1 ? "보관했어요" : "\(ids.count)개를 보관했어요"), API.all(.archive, threads: ids))
    }

    public func unarchive(threads ids: [Int]) {
        act(API.all(.unarchive, threads: ids), on: threads.archived) { rows in rows.removeAll { ids.contains($0.id) } }
        threads.bench.touch()
    }

    public func delete(threads ids: [Int]) {
        hide(ids, say(ids.count == 1 ? "스레드를 지웠어요" : "스레드 \(ids.count)개를 지웠어요"), API.all(.delete, threads: ids))
    }

    private func hide(_ ids: [Int], _ text: String, _ call: Call) {
        guard !ids.isEmpty else { return }
        let gone = Set(ids)
        let (bench, archived) = (threads.bench, threads.archived)
        later(
            text,
            hide: {
                [
                    bench.cover { rows in rows.removeAll { gone.contains($0.id) } },
                    archived.cover { rows in rows.removeAll { gone.contains($0.id) } },
                    guess { world in
                        world.pending.removeAll { gone.contains($0.id) }
                        world.running.removeAll { gone.contains($0.id) }
                    },
                ]
            },
            show: { [weak self] ids, keeps in
                bench.uncover(ids[0], keeps: keeps)
                archived.uncover(ids[1], keeps: keeps)
                self?.unguess(ids[2], keeps: keeps)
            }, send: call)
    }

    /// 여기서부터 다시 말하기. 쓰는 칸에 다시 넣을 말을 돌려준다.
    public func rewind(thread: Int, to talk: Int) async -> String? {
        do throws(Fault) {
            let back = try await wire.ask(API.rewind(thread: thread, talk: talk))
            threads.refresh(thread)
            if let line = back.line { tell(line) }
            return back.text
        } catch {
            tell(error.line, .fault)
            return nil
        }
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
        act(call, on: threads.trash) { trash in trash.rows.removeAll { $0.id == row.id } }
        threads.bench.touch()
        projects.cards.touch()
        memos.page.touch()
    }

    /// 되돌릴 수 없다. 화면이 그 자리에서 한 번 더 물은 뒤에만 부른다.
    public func emptyTrash() {
        act(API.emptyTrash, on: threads.trash) { $0.rows = [] }
    }

    // MARK: 프로젝트

    public func add(project: String, about: String? = nil) {
        act(API.add(project: project, about: about), on: projects.cards) { rows in
            guard !rows.contains(where: { $0.name == project }), let new = Project(["name": .string(project), "about": JSON(about)]) else { return }
            rows.insert(new, at: 0)
        }
    }

    public func rename(project: String, to name: String) {
        act(API.rename(project: project, to: name), on: projects.cards) { rows in
            if let i = rows.firstIndex(where: { $0.name == project }) { rows[i].name = name }
        }
    }

    public func pin(project: String, _ on: Bool) {
        act(API.pin(project: project, on), on: projects.cards) { rows in
            if let i = rows.firstIndex(where: { $0.name == project }) { rows[i].isPinned = on }
        }
    }

    public func delete(project: String) {
        let cards = projects.cards
        later(
            say("\(project) 프로젝트를 지웠어요"), hide: { [cards.cover { rows in rows.removeAll { $0.name == project } }] },
            show: { cards.uncover($0[0], keeps: $1) }, send: API.delete(project: project))
    }

    /// 여러 스레드에 한꺼번에 나눠 맡긴다.
    public func assign(project: String, _ text: String, to targets: [API.Target], engine: String? = nil, level: Level? = nil) {
        act(API.assign(project: project, text, to: targets, engine: engine, level: level))
    }

    // MARK: 메모

    public func press(memo: Int, _ act: API.MemoAct) {
        let call = API.memo(memo, act)
        switch act {
        case .delete: hide(memo, say("메모를 지웠어요"), call)
        case .fold: hide(memo, say("메모를 접었어요"), call)
        case .seen: change(memo, call) { $0.isFresh = false }
        case .relook: change(memo, call) { $0.state = .reading }
        default: change(memo, call) { _ in }
        }
    }

    public func pin(memo: Int, _ on: Bool) { change(memo, API.pin(memo: memo, on)) { $0.isPinned = on } }
    public func rename(memo: Int, _ title: String) { change(memo, API.rename(memo: memo, title)) { $0.title = title } }
    public func write(memo: Int, _ text: String) { change(memo, API.write(memo: memo, text)) { $0.note = text } }

    private func change(_ memo: Int, _ call: Call, _ edit: @escaping (inout Memo) -> Void) {
        act(call, on: memos.page) { page in
            if let i = page.items.firstIndex(where: { $0.id == memo }) { edit(&page.items[i]) }
        }
        memos.change(memo, edit)
    }

    private func hide(_ memo: Int, _ text: String, _ call: Call) {
        let page = memos.page
        later(
            text, hide: { [page.cover { $0.items.removeAll { $0.id == memo } }] }, show: { page.uncover($0[0], keeps: $1) }, send: call)
    }

    /// 메모에 말을 걸거나, 메모로 일을 시작하거나, 다시 알려 달라고 한다. 답으로 온 메모를 그대로 보인다.
    public func tell(memo: Int, _ query: Query<Memo>) {
        Task {
            do throws(Fault) { memos.arrive(try await wire.ask(query)) } catch { tell(error.line, .fault) }
        }
    }

    public func add(memo text: String, url: URL? = nil, files: [Line.Attachment] = []) async -> Memo? {
        do throws(Fault) {
            let new = try await wire.ask(API.add(memo: text, url: url, files: files))
            memos.arrive(new)
            return new
        } catch {
            tell(error.line, .fault)
            return nil
        }
    }

    public func press(tip: Int, _ act: API.TipAct) {
        self.act(API.tip(tip, act), on: memos.tips) { page in
            guard [.hide, .keep, .later].contains(act), let i = page.fresh.firstIndex(where: { $0.id == tip }) else { return }
            let gone = page.fresh.remove(at: i)
            if act == .keep { page.kept.insert(gone, at: 0) }
        }
    }

    public func apply(tip: Int, words: String? = nil) { act(API.apply(tip: tip, words: words), on: memos.tips) { _ in } }
}
