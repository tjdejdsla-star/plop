import Foundation
import Observation
import PlopData
import PlopLink

/// 폰이 짝지은 컴퓨터들과의 줄. 열쇠는 열쇠고리에만 있고, 화면이 보는 목록(`computers`)은 열쇠를 따라간다.
///
///     let links = Links(keeping: .plop, as: Phone(name: "내 폰", app: "3.0"))
///     try await links.pair(ticket)              // 까닭(`Trouble`, `VaultTrouble`)을 던진다
///     links.computers.plop                      // 지금 보는 컴퓨터
///     links.state                               // 그 컴퓨터와 이어진 모습
@Observable public final class Links {
    public let computers: Computers
    /// 열쇠고리를 읽지 못했다. 폰을 켜고 잠금을 아직 풀지 않은 때이고, 짝이 없는 것이 아니다.
    public private(set) var isLocked = false

    private let road: Road
    @ObservationIgnored private let vault: (any Vault)?
    @ObservationIgnored private let phone: Phone
    @ObservationIgnored private var push: (token: Data, sandbox: Bool)?

    public init(keeping folder: URL?, as phone: Phone, vault: any Vault = Keychain()) {
        let road = Road { id in (try? vault.computer(id)).map { LinkTransport($0, as: phone, vault: vault) } }
        (self.road, self.phone, self.vault) = (road, phone, vault)
        computers = Computers(keeping: folder) { road.open($0.id) }
        road.joined = { [weak self] in self?.tellPush($0) }
        fit()
        computers.followNetwork()
    }

    /// 짝이 없는 길(시험, 둘러보기)을 폰의 틀에 끼운다. 여기에는 새로 짝지을 수 없다.
    public init(around computers: Computers) {
        (self.computers, road) = (computers, Road { _ in nil })
        (vault, phone) = (nil, Phone(name: "", app: ""))
    }

    /// 지금 보는 컴퓨터와 이어진 모습.
    public var state: LinkState { road.state }

    /// 이미 이어 둔 컴퓨터의 표인가. 새 QR 로 다시 이으면 열쇠는 그대로 쓴다.
    public func knows(_ ticket: Ticket) -> Bool { computers.all.contains { $0.id == ticket.computer } }

    // MARK: 짝

    /// 이 폰에서 컴퓨터를 손으로 끊었다. 그 뒤로는 묻지 않고 저절로 잇지 않는다. 앱을 새로 깔면 잊는다.
    public private(set) var hasLeft: Bool {
        get { UserDefaults.standard.bool(forKey: "left") }
        set { UserDefaults.standard.set(newValue, forKey: "left") }
    }

    /// 표로 짝짓고 바로 그 컴퓨터를 본다.
    public func pair(_ ticket: Ticket) async throws {
        guard let vault else { throw Trouble.expired }
        let line = try await LinkTransport.pair(ticket, as: phone, vault: vault)
        let new = await line.computer
        road.keep(line, for: new.id)
        hasLeft = false
        computers.add(Computer(id: new.id, name: new.name, family: new.family))
    }

    /// 짝을 끊는다. 열쇠부터 지워서, 하다가 앱이 닫혀도 되살아나지 않는다.
    public func unpair(_ id: String) async throws {
        let line = road.line(to: id)
        try vault?.remove(id)
        road.leave(id)
        hasLeft = true
        await computers.remove(id)
        try? await line?.unpair()
    }

    /// 열쇠고리와 목록을 맞춘다. 읽지 못하면 있던 것을 그대로 둔다.
    private func fit() {
        guard let vault else { return }
        do {
            let known = try vault.all().map { Computer(id: $0.id, name: $0.name) }
            isLocked = false
            computers.match(known)
        } catch {
            isLocked = computers.plop == nil
        }
    }

    // MARK: 켜고 끄기

    /// 앱이 앞으로 왔다.
    public func appear() {
        if isLocked { fit() }
        computers.appear()
    }

    /// 앱이 뒤로 갔다. 되돌리기를 기다리던 것을 보내고 줄을 놓을 때까지 기다린다.
    public func vanish() async { await computers.vanish() }

    /// 기다리지 않고 지금 다시 잇는다.
    public func retry() {
        if isLocked { fit() }
        Task { await road.current?.link.retry() }
        computers.appear()
    }

    // MARK: 알림

    /// 본체가 이 기기를 부르는 번호. 아직 받지 못했으면 nil.
    public var pushName: String? { push?.token.map { String(format: "%02x", $0) }.joined() }

    /// iOS 가 준 기기 번호. 켤 때마다 온다. 짝지은 컴퓨터마다 이어지는 대로 알린다.
    public func push(_ token: Data, sandbox: Bool) {
        push = (token, sandbox)
        road.told = []
        for computer in computers.all {
            guard computer.id == road.current?.id else {
                // 보고 있지 않은 컴퓨터는 잠깐 이어 알리고 놓는다. 꺼져 있으면 다음에 켤 때 다시 알린다
                if let line = road.line(to: computer.id) { Task { try? await line.pushOn(token, sandbox: sandbox) } }
                continue
            }
            if case .connected = state { tellPush(computer.id) }
        }
    }

    private func tellPush(_ id: String) {
        guard let push, let line = road.current, line.id == id, road.told.insert(id).inserted else { return }
        Task { [road] in
            do { try await line.link.pushOn(push.token, sandbox: push.sandbox) } catch { road.told.remove(id) }
        }
    }
}

/// 지금 보는 컴퓨터까지의 줄 하나와 그 모습.
@Observable private final class Road {
    private(set) var state = LinkState.resting
    @ObservationIgnored private(set) var current: (id: String, link: LinkTransport)?
    /// 이번에 켠 뒤로 기기 번호를 알린 컴퓨터.
    @ObservationIgnored var told: Set<String> = []
    /// 이어질 때마다.
    @ObservationIgnored var joined: (String) -> Void = { _ in }
    /// 막 짝지어 이미 이어져 있는 줄. 새로 만들지 않고 넘겨준다.
    @ObservationIgnored private var fresh: (id: String, link: LinkTransport)?
    @ObservationIgnored private let make: (String) -> LinkTransport?
    @ObservationIgnored private var watch: Task<Void, Never>?

    init(_ make: @escaping (String) -> LinkTransport?) { self.make = make }

    func keep(_ link: LinkTransport, for id: String) { fresh = (id, link) }

    func line(to id: String) -> LinkTransport? { current?.id == id ? current?.link : make(id) }

    /// 끊을 컴퓨터는 더 살피지 않는다. 끊으려고 잠깐 이은 것을 보고 알림을 다시 맡기면 안 된다.
    func leave(_ id: String) {
        told.remove(id)
        guard current?.id == id else { return }
        watch?.cancel()
        (current, state) = (nil, .resting)
    }

    /// 이 컴퓨터를 보기 시작한다.
    func open(_ id: String) -> (any Transport)? {
        watch?.cancel()
        current = nil
        state = .resting
        guard let link = fresh?.id == id ? fresh?.link : make(id) else { return nil }
        fresh = nil
        current = (id, link)
        watch = Task { [weak self, states = link.states()] in
            for await new in states {
                guard let self, !Task.isCancelled else { return }
                state = new
                if case .connected = new { joined(id) }
            }
        }
        return link
    }
}

public nonisolated extension URL {
    /// 앱과 위젯, 알림, 공유 메뉴가 함께 쓰는 폴더. 무리의 이름은 앱의 Info.plist 에 `PlopGroup` 으로 적혀 있다.
    static var plop: URL {
        let group = Bundle.main.object(forInfoDictionaryKey: "PlopGroup") as? String
        return group.flatMap { FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: $0) }?
            .appending(path: "Library/Application Support") ?? .applicationSupportDirectory
    }
}
