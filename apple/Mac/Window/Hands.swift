import AppKit
import PlopData
import PlopScreens
import PlopStore

/// 메뉴와 글쇠, 막대의 단추가 하는 일. 창 하나에 대해서 한다.
struct Hands {
    private let studio: Studio
    private let plop: Plop?
    private let apart: (Int) -> Void

    init(_ studio: Studio, _ plop: Plop?, apart: @escaping (Int) -> Void = { _ in }) {
        self.studio = studio
        self.plop = plop
        self.apart = apart
    }

    // MARK: 할 수 있나

    func can(_ deed: Deed) -> Bool {
        guard let plop else { return deed == .closeWindow }
        return switch deed {
        case .back: studio.canGoBack
        case .forward: studio.canGoAhead
        case .list: canFlipList
        case .aside: canFlipAside
        case .reopen: studio.tabs.canReopen && !studio.isSolo
        case .nextTab, .lastTab: studio.tabs.all.count > 1
        case .nextTurn: plop.work.count > 0
        case .stop: canStop
        case .changes, .terminal: studio.aside.latest?.thread == studio.thread && studio.thread != nil
        case .apart, .pin, .unread, .mute, .folder, .archive, .delete: studio.thread != nil
        default: true
        }
    }

    var canFlipList: Bool { studio.scene.list != nil && !(studio.scene.main == nil && !studio.canGoBack) }
    var canFlipAside: Bool { studio.thread != nil || !studio.aside.look(nil).stack.isEmpty }


    private var row: Bench? { studio.thread.flatMap { id in plop?.threads.bench.value?.first { $0.id == id } } }
    private var isMuted: Bool { studio.thread.map { plop?.settings.notice?.mutedThreads.contains($0) ?? false } ?? false }

    /// 지금 모습에 맞춘 이름.
    func words(_ deed: Deed) -> String {
        switch deed {
        case .pin where row?.isPinned == true: say("고정 풀기")
        case .mute where isMuted: say("알림 다시 받기")
        case .settings: say("설정…")
        default: deed.words
        }
    }

    // MARK: 하기

    func callAsFunction(_ deed: Deed) {
        switch deed {
        case .newThread: newThread()
        case .apart: if let id = studio.thread { apart(id) }
        case .terminal: look(.terminal)
        case .changes: look(.changes)
        case .closeTab: closeTab()
        case .closeWindow: NSApp.keyWindow?.performClose(nil)
        case .reopen: studio.reopen()
        case .list: list()
        case .aside: aside()
        case .larger: Taste.zoom(1)
        case .smaller: Taste.zoom(-1)
        case .normal: Taste.zoom(nil)
        case .refresh: plop?.wake(isNewPath: true)
        case .back: studio.back()
        case .forward: studio.forward()
        case .find: studio.isFinding = true
        case .nextTurn: nextTurn()
        case .nextTab: tab(1)
        case .lastTab: tab(-1)
        default: if let menu = deed.menu { studio.pick(menu) } else if let plop { thread(deed, plop) }
        }
    }

    private func thread(_ deed: Deed, _ plop: Plop) {
        switch deed {
        case .above: step(-1, plop)
        case .below: step(1, plop)
        default: if let id = studio.thread { act(deed, id, plop) }
        }
    }

    private func act(_ deed: Deed, _ id: Int, _ plop: Plop) {
        switch deed {
        case .stop: stop()
        case .pin: plop.pin(thread: id, row?.isPinned != true)
        case .unread: plop.unseen(thread: id)
        case .mute: plop.mute(thread: id, !isMuted)
        case .folder: look(.files)
        case .archive: plop.archive(threads: [id])
        case .delete: plop.delete(threads: [id])
        default: break
        }
    }

    /// 멈춘 것은 아래 알림에서 되돌릴 수 있다.
    func stop() {
        if let id = studio.thread {
            plop?.stop(thread: id)
        } else if isHome, let talk = plop?.home.answering {
            plop?.stop(talk: talk)
        }
    }

    var canStop: Bool { studio.thread.map { plop?.threads.open($0).canStop == true } ?? (isHome && plop?.home.answering != nil) }
    private var isHome: Bool { studio.scene.main == .home }

    /// 프로젝트의 방을 보고 있으면 그 프로젝트의 새 스레드로.
    private func newThread() {
        if case .room(let name, _) = studio.scene.main { studio.go(.newThread(project: name)) } else { studio.go(.newThread()) }
    }

    private func look(_ part: Aside.Part) {
        guard let id = studio.thread else { return }
        studio.aside.pick(part, id)
        studio.keep()
    }

    private func closeTab() {
        if let id = studio.thread, !studio.isSolo { studio.close(tab: id) } else { NSApp.keyWindow?.performClose(nil) }
    }

    /// 목록을 접고 편다. 좁아서 숨은 것이면 목록과 하던 일을 오간다.
    func list() { studio.flipList(isTight: Fit(studio, side: false).isTight) }

    func aside() {
        guard let id = studio.thread else { return studio.aside.close(nil) }
        let aside = studio.aside
        if aside.isShown(id, isWide: studio.width >= Fit.wide) {
            aside.close(id)
        } else {
            // 아직 결과가 없는 스레드에서 볼 것은 파일이다
            let isEmpty = aside.latest?.thread != id && plop?.threads.open(id).isLoading == false
            aside.pick(isEmpty ? .files : .preview, id)
        }
        studio.keep()
    }

    /// 답할 것이 있는 다음 스레드. 스레드가 없는 것만 남았으면 내 차례로 간다.
    private func nextTurn() {
        let ids = (plop?.work.turns ?? []).compactMap(\.thread)
        let now = studio.thread.flatMap(ids.firstIndex)
        guard let next = now.map({ ids[($0 + 1) % ids.count] }) ?? ids.first, next != studio.thread else { return studio.pick(.turns) }
        studio.go(.thread(next))
    }

    private func step(_ by: Int, _ plop: Plop) {
        if let id = plop.threads.board.step(from: studio.thread, by: by) { studio.go(.thread(id)) }
    }

    private func tab(_ by: Int) {
        let ids = shown.map(\.id)
        guard !ids.isEmpty else { return }
        let now = studio.thread.flatMap(ids.firstIndex) ?? 0
        studio.go(.thread(ids[(now + by + ids.count) % ids.count]))
    }

    /// 탭 줄에 보이는 것들.
    var shown: [TabFace] { plop.map { TabFace.all(studio.tabs.all, $0.threads.bench.value, now: studio.thread, $0) } ?? [] }
}
