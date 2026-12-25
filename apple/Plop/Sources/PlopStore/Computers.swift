import Foundation
import Network
import Observation
import PlopData

/// 이어 둔 컴퓨터 한 대.
public nonisolated struct Computer: Sendable, Hashable, Identifiable, Codable {
    public var id: String
    public var name: String
    /// "book-pro", "mini" 처럼 어떤 컴퓨터인지.
    public var family: String?

    public init(id: String, name: String, family: String? = nil) {
        self.id = id
        self.name = name
        self.family = family
    }

    /// 지금 이 컴퓨터(Mac 앱).
    public static let hereID = "here"
}

/// 이어 둔 컴퓨터들과 지금 보고 있는 것.
///
///     let computers = Computers(keeping: folder) { computer in Link(computer.id) }   // 폰
///     let computers = Computers(here: "내 Mac", folder: coreFolder, keeping: folder)   // Mac
@Observable public final class Computers {
    public private(set) var all: [Computer]
    /// 지금 보고 있는 컴퓨터의 plop. 이어 둔 것이 없으면 nil.
    public private(set) var plop: Plop?

    @ObservationIgnored private let folder: URL?
    @ObservationIgnored private let connect: (Computer) -> (any Transport)?
    @ObservationIgnored private let watch = NWPathMonitor()
    @ObservationIgnored private var dawn: Task<Void, Never>?
    @ObservationIgnored private var isShown = false
    /// 마지막으로 고른 컴퓨터. 열쇠를 아직 못 읽어 열지 못했어도 잊지 않는다.
    @ObservationIgnored private var wanted: String?
    /// 지금 나가는 길(Wi-Fi, 셀룰러). 바깥 nil 은 아직 모름, 안쪽 nil 은 길이 없음.
    @ObservationIgnored private var path: String??

    /// 디스크에 남기는 것. 앱이 떠 있지 않을 때는 위젯과 알림도 읽는다.
    nonisolated struct Kept: Codable {
        var all: [Computer]
        var chosen: String?

        static func read(in folder: URL?) -> Kept? {
            folder.flatMap { try? Data(contentsOf: $0.appending(path: "computers.json")) }.flatMap { try? JSONDecoder().decode(Kept.self, from: $0) }
        }
    }

    /// `connect` 는 그 컴퓨터에 닿는 길을 만든다. 열쇠가 없으면 nil.
    public init(keeping folder: URL?, connect: @escaping (Computer) -> (any Transport)?) {
        self.folder = folder
        self.connect = connect
        let kept = Kept.read(in: folder)
        all = kept?.all ?? []
        wanted = kept?.chosen
        if let first = all.first(where: { $0.id == kept?.chosen }) ?? all.first { plop = make(first) }
        dawn = Task { [weak self] in
            for await _ in NotificationCenter.default.notifications(named: .NSCalendarDayChanged).map({ _ in }) { self?.plop?.turnDay() }
        }
    }

    /// Mac 앱. 본체의 자료 폴더에 적힌 문 번호로 찾아간다.
    public convenience init(here name: String, folder core: URL, keeping folder: URL?) {
        self.init(keeping: folder) { _ in LocalTransport(folder: core) }
        let here = Computer(id: Computer.hereID, name: name)
        if all != [here] || plop == nil {
            all = [here]
            plop = make(here)
        }
    }

    deinit {
        watch.cancel()
        dawn?.cancel()
    }

    public var chosen: String? { plop?.id }

    public func choose(_ id: String) {
        guard id != plop?.id, let computer = all.first(where: { $0.id == id }) else { return }
        leave()
        plop = make(computer)
        wanted = id
        keep()
        if isShown { show() }
    }

    /// 새로 짝지은 컴퓨터. 바로 그것을 본다.
    public func add(_ computer: Computer) {
        all.removeAll { $0.id == computer.id }
        all.append(computer)
        if plop?.id == computer.id {
            leave()
            plop = nil
        }
        choose(computer.id)
    }

    public func rename(_ id: String, _ name: String) {
        guard let i = all.firstIndex(where: { $0.id == id }) else { return }
        all[i].name = name
        keep()
    }

    /// 짝을 끊는다. 이 기기에 남겨 둔 것도 지운다.
    public func remove(_ id: String) async {
        all.removeAll { $0.id == id }
        if let plop, plop.id == id {
            self.plop = nil
            await plop.forget()
            if let next = all.first { choose(next.id) }
        }
        if let place = Self.place(id, in: folder) { try? FileManager.default.removeItem(at: place) }
        keep()
    }

    /// 열쇠가 있는 컴퓨터만 남긴다. 목록에 없던 것은 더한다(앱을 지웠다 다시 깔아도 열쇠는 남아 있다).
    public func match(_ known: [Computer]) {
        let all = all.filter { kept in known.contains { $0.id == kept.id } } + known.filter { new in !self.all.contains { $0.id == new.id } }
        if all != self.all { self.all = all }
        if let plop, all.contains(where: { $0.id == plop.id }) { return keep() }
        leave()
        plop = nil
        guard let next = all.first(where: { $0.id == wanted }) ?? all.first else { return keep() }
        choose(next.id)
    }

    // MARK: 보이고 가려지고

    /// 앱이 앞에 나왔다. 기다리지 않고 바로 잇는다.
    public func appear() {
        isShown = true
        show()
    }

    private func show() {
        plop?.wake()
        plop?.presence.start()
    }

    /// 앱이 뒤로 갔다(폰) 또는 닫힌다(Mac). 되돌리기를 기다리던 것을 보내고 줄을 놓는다.
    public func vanish() async {
        isShown = false
        await plop?.rest()
    }

    private func leave() {
        guard let plop else { return }
        Task { await plop.rest() }
    }

    private func make(_ computer: Computer) -> Plop? {
        connect(computer).map { Plop(id: computer.id, name: computer.name, over: $0, keeping: Self.place(computer.id, in: folder)) }
    }

    nonisolated static func place(_ id: String, in folder: URL?) -> URL? {
        let safe = String(id.filter { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") })
        return safe.isEmpty ? nil : folder?.appending(path: "computers/\(safe)")
    }

    private func keep() {
        guard let folder, let data = try? JSONEncoder().encode(Kept(all: all, chosen: plop?.id ?? wanted)) else { return }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? data.write(to: folder.appending(path: "computers.json"), options: Cache.options)
    }

    /// Wi-Fi 와 셀룰러를 오가면 앞의 줄은 죽어 있다. 바뀐 순간 바로 다시 잇는다.
    /// 바로 이 컴퓨터의 본체에 닿는 길은 네트워크와 상관없어서 Mac 앱은 부르지 않는다.
    public func followNetwork() {
        watch.pathUpdateHandler = { [weak self] path in
            let way = path.status == .satisfied ? path.availableInterfaces.first.map { "\($0.name)" } ?? "on" : nil
            Task { @MainActor in self?.moved(to: way) }
        }
        watch.start(queue: DispatchQueue(label: "plop.path"))
    }

    private func moved(to way: String?) {
        let before = path
        path = .some(way)
        // 처음 알려 주는 것은 바뀐 것이 아니다
        guard let before, let way, way != before, isShown else { return }
        plop?.wake(isNewPath: true)
    }
}
