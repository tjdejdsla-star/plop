import Foundation
import Observation
import PlopData

/// 메모와 먼저 꺼낸 생각.
@Observable public final class Memos {
    public private(set) var counts = World.Memos()
    public let page: Shelf<MemoPage>
    public let tips: Shelf<TipPage>
    public var filter = API.MemoFilter() { didSet { if filter != oldValue { page.ask(API.memos(filter)) } } }

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        page = nudges.shelf(wire, API.memos(), on: ["memos"], keeps: true)
        tips = nudges.shelf(wire, API.tips, on: ["suggest"])
    }

    func take(_ world: World) {
        if counts != world.memos { counts = world.memos }
    }

    /// 메모 하나를 연다. 목록에서 알던 것을 먼저 보인다.
    public func open(_ id: Int) -> Shelf<Memo> {
        let shelf = nudges.shared(wire, API.memo(id), on: ["memos"])
        if shelf.value == nil, let known = page.value?.items.first(where: { $0.id == id }) { shelf.put(known) }
        return shelf
    }

    func arrive(_ memo: Memo) {
        (nudges.known(API.memo(memo.id).call) as Shelf<Memo>?)?.put(memo)
        page.touch()
    }

    /// 열어 둔 메모에도 같은 것을 바꿔 보인다.
    func cover(_ id: Int, _ edit: @escaping (inout Memo) -> Void) -> Cover {
        (nudges.known(API.memo(id).call) as Shelf<Memo>?)?.cover(edit) ?? { _ in }
    }
}

/// 프로젝트와 그 방.
@Observable public final class Projects {
    public let cards: Shelf<[Project]>
    /// 방에 쓴 말 가운데 아직 가는 중인 것.
    public private(set) var sending: [String: [Sending]] = [:]
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        cards = nudges.shelf(wire, API.projects, on: ["inbox", "done"], keeps: true)
    }

    func take(sending all: [Sending]) {
        let new = Dictionary(grouping: all.filter { $0.line.thread == nil && $0.line.project != nil }) { $0.line.project ?? "" }
        if sending != new { sending = new }
    }

    /// 프로젝트 방. 화면이 들고 있는 동안만 새것으로 맞춘다.
    public func room(_ name: String) -> Shelf<RoomPage> { nudges.shared(wire, API.room(name), on: ["inbox", "jobs", "done", "asks", "talk"]) }
    func reload(_ name: String) async { await (nudges.known(API.room(name).call) as Shelf<RoomPage>?)?.reload() }
    /// 더 오래된 것.
    public func older(_ name: String, than date: Date) async -> RoomPage? { try? await wire.ask(API.room(name, before: date)) }
}

/// 저절로 하는 일.
@Observable public final class Auto {
    public private(set) var bookings: [Booking] = []
    /// 새로 온 신호의 수.
    public private(set) var fresh = 0
    public let addons: Shelf<[Addon]>
    public let signals: Shelf<SignalPage>
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        addons = nudges.shelf(wire, API.addons, on: ["addons"])
        signals = nudges.shelf(wire, API.signals, on: ["signals"])
    }

    func take(_ world: World) {
        if bookings != world.bookings { bookings = world.bookings }
        if fresh != world.signals { fresh = world.signals }
    }

    /// 달력의 며칠.
    public func days(from: String, to: String) -> Shelf<[Day]> { nudges.shared(wire, API.days(from: from, to: to), on: ["schedule", "today"]) }
    /// 적은 말을 어떻게 알아들었는지.
    public func preview(_ form: API.BookingForm) async -> BookingDraft? { try? await wire.ask(API.preview(booking: form)) }
    /// 지난 차례들.
    public func runs(_ booking: Int) -> Shelf<[Booking.Run]> { nudges.shared(wire, API.runs(booking: booking), on: ["schedule", "jobs"]) }
    public func why(_ booking: Int) async -> String? { try? await wire.ask(API.why(booking: booking)) }
    /// 이런 것도 시킬 수 있다는 보기.
    public func ideas() async -> [BookingIdeas] { (try? await wire.ask(API.bookingIdeas)) ?? [] }
    /// 만들고 있는 기능의 계획.
    public func plan(_ id: String) -> Shelf<AddonPlan> { nudges.shared(wire, API.plan(id), on: ["addons"]) }
}

/// 설정.
@Observable public final class Settings {
    public private(set) var usage: Usage?
    public private(set) var notice: Notice?
    /// 한도에 걸려 다른 AI 가 대신 한 일들.
    public private(set) var redo: [Redo] = []
    public private(set) var gitHub: GitHub?
    public private(set) var depth = Depth.mid

    public let engines: Shelf<Engines>
    public let permission: Shelf<Permission>
    public let grants: Shelf<[Grant]>
    public let phones: Shelf<Phones>
    public let update: Shelf<Update>
    public let sheets: Shelf<[Sheet]>
    public let accounts: Shelf<[Account]>
    public let otherAIs: Shelf<[OtherAI]>
    public let me: Shelf<AboutMe>
    /// 이 Mac 에 열려 있는 권한. 폰에서는 받지 못한다.
    public let access: Shelf<Access>
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        // 모델 목록은 AI 마다 물어야 해서 몇 초 걸린다. 고르는 자리가 비어 보이지 않게 남겨 둔다
        engines = nudges.shelf(wire, API.engines, on: ["engines"], keeps: true)
        permission = nudges.shelf(wire, API.permission, on: ["permissions", "asks"])
        grants = nudges.shelf(wire, API.remembered, on: ["asks"])
        phones = nudges.shelf(wire, API.phones, on: ["links", "notice"])
        update = nudges.shelf(wire, API.update, on: ["update"])
        sheets = nudges.shelf(wire, API.sheets, on: ["me"])
        accounts = nudges.shelf(wire, API.accounts, on: ["engines"], keeps: true)
        otherAIs = nudges.shelf(wire, API.otherAIs, on: ["engines"])
        me = nudges.shelf(wire, API.me, on: ["me"])
        access = nudges.shelf(wire, API.access, on: [])
    }

    func take(_ world: World) {
        if usage != world.usage { usage = world.usage }
        if redo != world.redo { redo = world.redo }
        if notice != world.notice { notice = world.notice }
        if gitHub != world.gitHub { gitHub = world.gitHub }
        if depth != world.depth { depth = world.depth }
    }

    /// 지나간 허용을 보여 주는 날 수.
    public static let logDays = 30

    public func log(days: Int = logDays) -> Shelf<[Passed]> { nudges.shared(wire, API.permissionLog(days: days), on: []) }
    /// 며칠 동안 쓴 양.
    public func spent(days: Int) -> Shelf<Spent> { nudges.shared(wire, API.spent(days: days), on: ["usage"]) }
    public func sheet(_ id: String) -> Shelf<Sheet> { nudges.shared(wire, API.sheet(id), on: ["me"]) }
}

/// 찾기. 글이 바뀌고 잠깐 멈추면 찾는다.
@Observable public final class Search {
    public var text = "" { didSet { if text != oldValue { look() } } }
    public var place: Found.Kind? { didSet { if place != oldValue { look() } } }
    public private(set) var results: [Found] = []
    public private(set) var line: String?
    public private(set) var isLooking = false
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private var task: Task<Void, Never>?

    init(_ wire: Wire) {
        self.wire = wire
    }

    private func look() {
        task?.cancel()
        let said = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !said.isEmpty else {
            results = []
            line = nil
            isLooking = false
            return
        }
        isLooking = true
        task = Task {
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            let found = try? await wire.ask(API.find(said, in: place))
            // 더 쓴 뒤에 온 옛 답은 버린다
            guard !Task.isCancelled else { return }
            results = found?.items ?? []
            line = found?.line
            isLooking = false
        }
    }
}

/// 작업 폴더의 파일과 터미널.
@Observable public final class Files {
    public let terminals: Shelf<[Terminal]>
    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private let nudges: Nudges

    init(_ wire: Wire, _ nudges: Nudges) {
        self.wire = wire
        self.nudges = nudges
        terminals = nudges.shelf(wire, API.terminals, on: ["terms"])
    }

    public func folder(_ path: String, in root: String) -> Shelf<Folder> { nudges.shared(wire, API.folder(path, in: root), on: []) }
    public func page(_ path: String, in root: String) -> Shelf<Page> { nudges.shared(wire, API.page(path, in: root), on: []) }

    /// 고친 글을 남기고 새 표를 돌려준다. 다른 데서 먼저 고쳤으면 `Fault.refused(409)`.
    public func save(_ page: Page, in root: String, _ text: String) async throws(Fault) -> String {
        try await wire.ask(API.write(page.path, in: root, text, tag: page.tag))
    }

    public func openTerminal(in folder: String?, run: String? = nil, columns: Int, rows: Int) async throws(Fault) -> Terminal {
        let new = try await wire.ask(API.openTerminal(in: folder, run: run, columns: columns, rows: rows))
        terminals.touch()
        return new
    }

    /// 터미널이 뱉는 것을 이어서 받는다. 그만 읽으면 멈춘다.
    public func output(of terminal: String) -> AsyncStream<Output> {
        let wire = wire
        return AsyncStream { feed in
            let task = Task {
                var next = 0
                while !Task.isCancelled {
                    do throws(Fault) {
                        let new = try await wire.ask(API.output(terminal: terminal, since: next))
                        next = new.next
                        if !new.data.isEmpty || !new.isAlive || new.isReset { feed.yield(new) }
                        if !new.isAlive { break }
                    } catch {
                        guard error.isPassing else { break }
                        try? await Task.sleep(for: .seconds(1))
                    }
                }
                feed.finish()
            }
            feed.onTermination = { _ in task.cancel() }
        }
    }

    public func type(_ data: String, in terminal: String) { send(API.type(terminal: terminal, data)) }
    public func resize(_ terminal: String, columns: Int, rows: Int) { send(API.resize(terminal: terminal, columns: columns, rows: rows)) }
    public func rename(_ terminal: String, _ title: String) { send(API.rename(terminal: terminal, title)) }
    public func close(_ terminal: String) { send(API.close(terminal: terminal)) }

    /// 누른 글자가 뒤바뀌지 않게 하나씩 차례로 보낸다.
    @ObservationIgnored private var line: Task<Void, Never>?
    private func send(_ call: Call) {
        let before = line
        line = Task {
            await before?.value
            _ = try? await wire.tell(call)
        }
    }
}
