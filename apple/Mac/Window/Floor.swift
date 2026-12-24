import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import SwiftUI

/// 창의 바닥: 목록, 하던 일, 살펴보기. 목록은 바닥에 바로 놓이고 나머지는 저마다 판이다.
struct Floor: View {
    let studio: Studio
    @AppStorage(Self.listKey) private var list = Double(Fit.usualList)
    @AppStorage(Self.shareKey) private var share = Fit.usualShare
    @Environment(\.accessibilityReduceMotion) private var isCalm
    @AppStorage(LateWork.key) private var hasLate = false
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail
    @Environment(\.go) private var go
    @Environment(Plop.self) private var plop

    static let listKey = "studio.list", shareKey = "studio.share"

    var body: some View {
        let fit = Fit(studio, list: list, share: share)
        HStack(spacing: 0) {
            if fit.hasList, let place = studio.scene.list {
                ListPane(studio: studio, place: place).frame(width: fit.list)
                DeskGrip(say("목록"), width: fit.list) { list = Double(min(410, max(224, $0 ?? Fit.usualList))) }
            }
            main(fit).frame(width: fit.main)
            if fit.hasSide {
                DeskGrip(say("검토 창"), width: fit.side, isTrailing: true) { width in
                    share = width.map { min(0.72, max(0.27, $0 / max(fit.room, 1))) } ?? Fit.usualShare
                }
                AsidePane(studio: studio, width: fit.side).frame(width: fit.side).deskPane()
            }
        }
        .padding(.leading, studio.isSolo ? Fit.gap : 0)
        .padding(.trailing, Fit.edge)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .animation(isCalm ? nil : .smooth(duration: 0.22), value: Shape(fit))
        .environment(\.here, studio.scene.main)
        .environment(\.roomPart, Bindable(studio).roomPart)
        .background { Scout(studio: studio) }
        .task(id: plop.threads.bench.value == nil) {
            if let rows = plop.threads.bench.value { Taste.Manner.settle(isNew: rows.isEmpty) }
        }
    }

    /// 이것이 달라질 때만 미끄러진다. 끌거나 창을 키울 때는 바로 따라간다.
    private struct Shape: Equatable {
        let hasList: Bool, hasSide: Bool

        init(_ fit: Fit) { (hasList, hasSide) = (fit.hasList, fit.hasSide) }
    }

    @ViewBuilder private func main(_ fit: Fit) -> some View {
        if studio.scene.main == .home {
            HomeView()
        } else if isBlank {
            VStack(spacing: 15) {
                Glyph(.tray, 24, .light).foregroundStyle(Tone.muted)
                Text(say("아직 프로젝트가 없어요")).type(14, .semibold).foregroundStyle(Tone.text)
                GlassButton(say("맡기러 가기"), size: .small) {
                    studio.go(.home)
                    plop.pens[.home].isTyping = true
                }
            }
            .padding(24)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .deskPane()
        } else if studio.scene.menu == .made, let place = studio.scene.main, let made = MadePane.Made(place, plop) {
            MadePane(studio: studio, made: made, width: fit.main).id(place).deskPane()
        } else {
            VStack(spacing: 0) {
                if studio.isAtDesk, !studio.isSolo { TabStrip(studio: studio, width: fit.main) }
                if let place = studio.scene.main {
                    PlaceView(place).id(place.face)
                        .environment(\.newProject) { studio.over = .project }
                        .environment(\.beside, studio.room.flatMap { studio.aside.subject(in: $0, plop.threads.board.rooms[$0] ?? []) })
                        .environment(\.hasTurnsBeside, fit.hasList && studio.scene.menu == .turns)
                        .environment(\.go, Go { if !studio.look(at: $0, plop) { go($0) } })
                } else if plop.isOut {
                    HomeOff(plop: plop).padding(24).frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    Text(hint ?? "").type(14).foregroundStyle(Tone.faint).frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                if hasLate, manner == .detail, studio.isAtDesk, !studio.isSolo, !studio.isQuiet, studio.height >= LateWork.least {
                    LateWork(studio: studio, width: fit.main, isLow: studio.height < 940)
                }
            }
            .deskPane()
        }
    }

    /// 왼쪽 목록이 비어 고를 것이 없을 때. 아직 받는 중이거나 못 받았으면 목록이 말한다.
    private var hint: String? {
        switch studio.scene.menu {
        case .memos: plop.memos.page.value == nil ? nil : say("왼쪽에서 메모를 고르면 여기에 보여요")
        case .made: say("왼쪽에서 고르면 미리 볼 수 있어요")
        case .auto, .turns: say("왼쪽에서 고르면 여기에 보여요")
        default: nil
        }
    }

    /// 프로젝트도 스레드도 아직 없다.
    private var isBlank: Bool {
        studio.scene.menu.keepsDesk && studio.scene.main == nil && plop.projects.cards.value?.isEmpty == true && plop.threads.bench.value?.isEmpty == true
    }
}

private extension Place {
    /// 이것이 같으면 화면을 새로 짓지 않고 이어 쓴다.
    var face: AnyHashable { if case .thread(let id, _) = self { id } else { self } }
}

/// 왼쪽 목록 칸. 여기서 고른 것은 늘 하던 일 자리에 열린다.
private struct ListPane: View {
    let studio: Studio
    let place: Place
    @Environment(Plop.self) private var plop
    @FocusState private var isHere: Bool

    var body: some View {
        Group {
            switch place {
            case .bench: ThreadTree(project: studio.project(plop), showAll: studio.openAll) { studio.over = .project }
            case .turns: TurnsDesk()
            case .record: RecordDesk(openTalk: studio.openTalk)
            case .made(let project): MadeDesk(in: project, openWall: studio.openWall).id(place)
            default: PlaceView(place).id(place)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .clipped()
        .environment(\.ground, Tone.desk)
        .environment(\.go, Go {
            studio.goFromList($0)
            // 고른 다음부터 화살표로 위아래 스레드를 볼 수 있게
            isHere = place == .bench
        })
        .environment(\.lands, Go { studio.fill($0) })
        .environment(\.leave, place == studio.scene.menu.first ? nil : Leave { studio.leaveList() })
        .focusable(place == .bench)
        .focused($isHere)
        .focusEffectDisabled()
        .onKeyPress(.upArrow) { step(-1) }
        .onKeyPress(.downArrow) { step(1) }
    }

    private func step(_ by: Int) -> KeyPress.Result {
        guard place == .bench, let id = studio.beside(by, plop) else { return .ignored }
        studio.go(.thread(id))
        return .handled
    }
}

extension Studio {
    /// 보고 있는 프로젝트. 프로젝트가 없는 스레드거나 "그 밖의 일"이면 nil.
    func project(_ plop: Plop) -> String? {
        switch scene.main {
        case .room(let name, _): name.isEmpty ? nil : name
        case .thread(let id, _): plop.threads.bench.value?.first { $0.id == id }?.project ?? plop.threads.open(id).chat?.project
        case .newThread(let project): project
        default: nil
        }
    }

    /// 살펴보기가 보여 줄 스레드: 보고 있는 것이거나, 방이면 그 안에서 고른 것.
    func subject(_ plop: Plop) -> Int? {
        thread ?? room.flatMap { aside.subject(in: $0, plop.threads.board.rows(in: $0)) }
    }

    /// 대화에서 결과를 누르면 그 위에 또 열지 않고, 살펴보기가 보여 주는 것을 그 결과로 바꾼다.
    func look(at place: Place, _ plop: Plop) -> Bool {
        guard isAtDesk, let now = subject(plop) else { return false }
        guard case .result(let job) = place else { return room != nil && place.isBeside && beside(place, now) }
        if let room {
            guard let row = plop.threads.board.rows(in: room).first(where: { $0.job == job }) else { return beside(place, now) }
            aside.pick(row.id, in: room)
        }
        guard let id = subject(plop) else { return false }
        aside.hold(aside.latest?.job == job || room != nil ? nil : job, id)
        aside.pick(.preview, id)
        unfoldAside()
        keep()
        return true
    }

    /// 방에는 제 스레드가 없어, 지금 살펴보는 스레드의 것 위에 연다.
    private func beside(_ place: Place, _ thread: Int) -> Bool {
        aside.open(place, thread, isDeeper: false)
        unfoldAside()
        return true
    }

    /// 나무에 보이는 차례로 위아래의 스레드. 끝에서는 처음으로 돌아온다.
    func beside(_ by: Int, _ plop: Plop) -> Int? {
        let board = plop.threads.board
        let names = (plop.projects.cards.value ?? []).map(\.name) + [""]
        let ids = names.filter { !board.isShut($0) }.flatMap { board.tree[$0] ?? [] }.map(\.id)
        guard !ids.isEmpty else { return nil }
        guard let now = thread.flatMap(ids.firstIndex) else { return by > 0 ? ids.first : ids.last }
        return ids[(now + by + ids.count) % ids.count]
    }
}

/// 보고 있는 스레드를 곁에서 살핀다: 새 결과가 왔는지, 지워졌는지, 메뉴를 막 열어 무엇을 먼저 보일지.
private struct Scout: View {
    let studio: Studio
    @Environment(Plop.self) private var plop

    private struct Alive: Equatable {
        let thread: Int?
        let isListed: Bool
    }

    private struct Need: Equatable {
        let menu: Studio.Menu
        let isEmpty: Bool
        let isKnown: Bool
    }

    var body: some View {
        let id = studio.thread, subject = studio.subject(plop)
        let rows = plop.threads.bench.value
        let latest = subject.flatMap { plop.threads.open($0).latest }
        let alive = Alive(thread: id, isListed: rows?.contains { $0.id == id } ?? false)
        Color.clear
            .onChange(of: latest, initial: true) { studio.aside.latest = latest }
            .onChange(of: alive) { old, new in
                // 방금까지 목록에 있던 것이 사라졌다. 되돌릴 수 있으니 탭은 남겨 두고 그 프로젝트의 방을 보인다
                if old.thread == new.thread, old.isListed, !new.isListed, let rows { studio.skip(to: studio.project(plop), among: rows.map(\.id)) }
            }
            .onChange(of: need, initial: true) { first() }
            .onChange(of: studio.scene.menu == .turns ? plop.work.turns.map(\.id) : [], initial: true) { if studio.scene.menu == .turns { ask() } }
            .task { await plop.threads.bench.watch() }
            .task { await plop.projects.cards.watch() }
            .task(id: studio.thread == nil ? subject : nil) { if studio.thread == nil, let subject { await plop.threads.open(subject).watch() } }
    }

    private var need: Need {
        Need(menu: studio.scene.menu, isEmpty: studio.scene.main == nil, isKnown: plop.projects.cards.value != nil && plop.threads.bench.value != nil)
    }

    /// 작업실을 처음 열면 첫 프로젝트의 방, 프로젝트가 없으면 가장 새 스레드.
    private func first() {
        guard studio.scene.menu.keepsDesk, studio.scene.main == nil else { return }
        if studio.scene.menu == .turns, plop.work.turns.contains(where: { $0.thread != nil }) { return ask() }
        if let project = plop.projects.cards.value?.first { return studio.fill(.room(project.name)) }
        let newest = plop.threads.bench.value?.max { ($0.updated ?? .distantPast) < ($1.updated ?? .distantPast) }
        if plop.projects.cards.value != nil, let newest { studio.fill(.thread(newest.id)) }
    }

    /// 내 차례를 열면 첫 물음의 스레드부터. 이미 물음이 있는 스레드를 보고 있으면 그대로 둔다.
    private func ask() {
        let ids = plop.work.turns.compactMap(\.thread)
        guard let first = ids.first, !ids.contains(studio.thread ?? 0) else { return }
        studio.fill(.thread(first))
    }
}

private extension OpenChat {
    var latest: Aside.Latest? {
        for case .result(let finish) in items.reversed() { return Aside.Latest(thread: id, job: finish.job, show: finish.shows.first) }
        return nil
    }
}
