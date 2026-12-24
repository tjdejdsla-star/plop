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
        case .changes, .terminal: subject != nil && studio.aside.latest?.thread == subject
        case .apart, .pin, .unread, .mute, .folder, .archive, .delete: studio.thread != nil
        default: true
        }
    }

    var canFlipList: Bool { studio.scene.list != nil && studio.isAtDesk }
    var canFlipAside: Bool { subject != nil || !studio.aside.look(nil).stack.isEmpty }
    /// 살펴보기가 보여 주는 스레드.
    private var subject: Int? { plop.flatMap(studio.subject) }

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
        case .find: studio.over = .find
        case .settings: studio.go(.settings(nil))
        case .help: studio.go(.help)
        case .keys: studio.go(.settings(.about, at: "/keys"))
        case .projects: studio.go(.projects)
        case .record: studio.openTalk()
        case .bench: studio.openAll()
        case .all, .findThread: findThread(deed == .all)
        case .nextTurn: nextTurn()
        case .nextTab: tab(1)
        case .lastTab: tab(-1)
        default: if let menu = deed.menu { studio.pick(menu, room: plop.flatMap(studio.project)) } else if let plop { thread(deed, plop) }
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

    /// 스레드와 방이면 그 프로젝트의 새 스레드, 메모면 새 메모, 그 밖에는 홈의 쓰는 칸.
    private func newThread() {
        if studio.isAtDesk {
            if let project = plop.flatMap(studio.project), !project.isEmpty { studio.go(.newThread(project: project)) } else { studio.over = .project }
            return
        }
        studio.over = nil
        if studio.scene.menu == .memos {
            plop?.pens[.memo(0)].isTyping = true
        } else {
            studio.pick(.home)
            plop?.pens[.home].isTyping = true
        }
    }

    /// 모든 스레드의 화면이면 그 찾는 칸에 커서를, 아니면 찾기 창을. isOpening 이면 그 화면부터 연다.
    private func findThread(_ isOpening: Bool) {
        if isOpening { studio.openAll() }
        guard studio.scene.main == .bench, studio.over == nil else { return studio.over = .find }
        plop?.threads.board.wantsFind = true
    }

    // MARK: esc

    /// 펴 둔 것을 하나씩 거둔다: 좁은 창에서 편 목록, 대화에 집중, 살펴보기 위에 연 것. 거둘 것이 없으면 하던 일을 멈춘다.
    func retreat() {
        if studio.isListFirst {
            studio.flipList()
        } else if studio.isQuiet {
            studio.flipQuiet()
        } else if isDeep {
            studio.aside.back(studio.thread ?? subject)
        } else {
            stop()
        }
    }

    var canRetreat: Bool { studio.isListFirst || studio.isQuiet || isDeep || canStop }
    private var isDeep: Bool { Fit(studio).hasSide && !studio.aside.look(studio.thread ?? subject).stack.isEmpty }

    private func look(_ part: Aside.Part) {
        guard let id = subject else { return }
        studio.aside.pick(part, id)
        if !Fit(studio).hasSide { studio.flipAside() }
        studio.keep()
    }

    private func closeTab() {
        if let id = studio.thread, !studio.isSolo { studio.close(tab: id, room: plop.flatMap(studio.project)) } else { NSApp.keyWindow?.performClose(nil) }
    }

    func list() { studio.flipList() }
    func aside() { studio.flipAside() }

    /// 답할 것이 있는 다음 스레드. 스레드가 없는 것만 남았으면 내 차례로 간다.
    private func nextTurn() {
        let ids = (plop?.work.turns ?? []).compactMap(\.thread)
        let now = studio.thread.flatMap(ids.firstIndex)
        guard let next = now.map({ ids[($0 + 1) % ids.count] }) ?? ids.first, next != studio.thread else { return studio.pick(.turns) }
        studio.go(.thread(next))
    }

    private func step(_ by: Int, _ plop: Plop) {
        if let id = studio.beside(by, plop) { studio.go(.thread(id)) }
    }

    private func tab(_ by: Int) {
        let ids = shown.map(\.id)
        guard !ids.isEmpty else { return }
        let now = studio.thread.flatMap(ids.firstIndex) ?? 0
        studio.go(.thread(ids[(now + by + ids.count) % ids.count]))
    }

    /// 탭 줄에 보이는 것들.
    var shown: [TabFace] { plop.map { TabFace.all(studio, $0) } ?? [] }
}
