import AppKit
import PlopData
import PlopDesign
import PlopScreens
import PlopStore
import PlopWater
import SwiftUI

/// 창 밖의 plop. 본체를 켜 두고, 메뉴 막대와 노치와 한 줄 창과 알림을 세우고, 새 판을 챙긴다.
/// 사람의 화면과 로그인 항목을 건드리므로 배포판에서만 세운다(`Here.outside`).
final class Outside {
    let keeper: Keeper
    let updater: Updater
    let quick: Quick
    private let computers: Computers
    private let doors: Doors
    private let bar: BarItem
    private let island: Island
    private let notices: Notices
    private let kin: Kin
    private var bell = Bell()
    private var key: (summon: Summon, ear: HotKey?)?
    /// 알림 소리로 떼어 둔 결.
    private var pack: WaterSound.Pack?
    private var ears: [Task<Void, Never>] = []
    private var watching: Task<Void, Never>?
    private let care = NSBackgroundActivityScheduler(identifier: "\(Bundle.main.bundleIdentifier ?? "plop").update")

    init(computers: Computers, doors: Doors, menu: @escaping () -> NSMenu, folder: URL) {
        self.computers = computers
        self.doors = doors
        let core = LocalTransport(folder: folder)
        kin = Kin(core)
        let version = Version(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0")
        let keeper = Keeper(.mac(folder: folder))
        let updater = Updater(version, .mac(folder: folder.appending(path: "update"), core: core), kept: .standard)
        self.keeper = keeper
        self.updater = updater
        let show: (Place?) -> Void = { doors.go($0) }
        let door = Door()
        quick = Quick(computers: computers, show: show)
        island = Island(computers: computers, show: show)
        notices = Notices(computers: computers, doors: doors)
        bar = BarItem(menu: menu) {
            BarView(computers: computers, show: { door.shut(); show($0) }, quit: { NSApp.terminate(nil) }).environment(keeper).environment(updater)
        }
        door.shut = { [weak bar] in bar?.close() }
    }

    /// 판이 자기를 닫을 때 부르는 손. 판과 그 속이 서로를 먼저 만들어야 해서 나중에 잇는다.
    private final class Door { var shut: () -> Void = {} }

    func start() {
        computers.appear()
        habits()
        listen()
        Task {
            await keeper.start()
            if case .stuck = keeper.state { updater.confirm(isUp: false) } else { updater.confirm(isUp: true) }
            computers.plop?.wake(isNewPath: true)
            kin.tend()
        }
        care.repeats = true
        care.interval = 3 * 3600
        care.tolerance = 3600
        care.qualityOfService = .background
        care.schedule { @Sendable [weak self] done in
            Task { @MainActor in await self?.tend() }
            done(.finished)
        }
    }

    // MARK: 지켜보기

    private func listen() {
        let computers = computers
        follow { computers.plop?.id } then: { [weak self] _ in
            guard let self, let plop = computers.plop else { return }
            plop.threads.bench.know()
            plop.ring = { [weak self, weak plop] in if let plop { self?.hear($0, from: plop) } }
        }
        follow { [keeper] in Shown(glance: computers.plop?.glance ?? Glance(), isUp: keeper.state == .on || computers.plop?.reach == .live) } then: { [weak self] now in
            self?.bar.show(now.glance, isUp: now.isUp)
            self?.island.see(now.glance)
            NSApp.dockTile.badgeLabel = now.glance.turns > 0 ? String(now.glance.turns) : nil
        }
        // 설정에서 켜고 끄거나 폰을 끊으면 바로 따른다
        follow { computers.plop?.settings.phones.value?.takesFamily } then: { [kin] _ in kin.tend() }
        // 다른 컴퓨터를 보고 있을 때 끊긴 것은 이 Mac 의 본체 탓이 아니다
        follow { computers.plop?.id == Computer.hereID && computers.plop?.reach == .away } then: { [keeper] isAway in if isAway { await keeper.lost() } }
        follow { computers.plop.map { $0.isTold && $0.reach == .live && $0.threads.running.isEmpty } ?? false } then: { [keeper] isIdle in if isIdle { await keeper.renew() } }
    }

    private nonisolated struct Shown: Equatable, Sendable { let glance: Glance, isUp: Bool }

    /// 지금 것 한 번, 그 뒤로는 달라질 때마다.
    private func follow<Value: Equatable & Sendable>(_ look: @escaping @MainActor @Sendable () -> Value, then act: @escaping (Value) async -> Void) {
        ears.append(Task {
            var last: Value?
            for await now in Observations(look) where now != last {
                last = now
                await act(now)
            }
        })
    }

    /// 설정에서 바꾼 것을 바로 따른다.
    func habits() {
        island.look()
        let wish = Taste.sound().pack
        if pack != wish {
            pack = wish
            Task { await Bells.lay(wish) }
        }
        let summon = Summon.current
        guard key?.summon != summon else { return }
        // 앞의 것을 먼저 놓아야 같은 글쇠를 다시 잡을 수 있다
        key = nil
        key = (summon, HotKey(summon) { [weak self] in self?.quick.toggle() })
    }

    func screensChanged() { island.look() }

    /// 보고 있는 동안 본체에 알린다. 그래야 폰이 함께 울리지 않는다. 본체는 1분 안의 것만 친다.
    func turn(front isFront: Bool) {
        watching?.cancel()
        watching = Task {
            repeat {
                await computers.plop?.looking(isVisible: isFront, thread: doors.thread)
                try? await Task.sleep(for: .seconds(30))
            } while isFront && !Task.isCancelled
        }
        // 시스템 설정에서 켜고 돌아온 것일 수 있다
        if isFront { Task { await keeper.look() } }
    }

    // MARK: 알림과 새 판

    private func hear(_ ring: Ring, from plop: Plop) {
        if ring.kind == .clear { return notices.clear(ring.names) }
        // 소리를 끈 프로젝트의 것인지 알려면 스레드 목록이 있어야 한다
        plop.threads.bench.know()
        let project = ring.thread.flatMap { id in plop.threads.bench.value?.first { $0.id == id }?.project }
        let around = Bell.Around(isWatching: NSApp.isActive, thread: doors.thread, isLocked: Self.isLocked, project: project)
        guard var new = bell.ring(ring, plop.settings.notice, around) else { return }
        guard new.chime.buttons == .reply, let asked = ring.message else { return notices.post(new.chime, insteadOf: new.also) }
        Task {
            new.chime.picks = await plop.picks(message: asked)
            notices.post(new.chime, insteadOf: new.also)
        }
    }

    private static var isLocked: Bool {
        (CGSessionCopyCurrentDictionary() as? [String: Any])?["CGSSessionScreenIsLocked"] as? Bool ?? false
    }

    private func tend() async {
        kin.tend()
        guard let plop = computers.plop else { return }
        await plop.settings.update.settle()
        let wish = plop.settings.update.value
        await updater.tend(
            UpdatePlan(isAuto: wish?.isAuto ?? true, takesPreview: wish?.isBeta ?? false),
            isBusy: plop.reach != .live || !plop.threads.running.isEmpty || NSApp.isActive)
    }
}
