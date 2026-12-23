import PlopGlance
import PlopStore
import UserNotifications
import WidgetKit

/// 위젯과 실시간 현황이 보는 한눈. Mac 의 메뉴 막대가 보는 것(PlopStore)과 이름이 같아 여기서 정해 둔다.
typealias Glance = PlopGlance.Glance

/// 앱이 아는 지금을 앱 밖에 전한다: 위젯의 쪽지, 아이콘의 수, 실시간 현황.
final class Telling {
    private let computers: Computers
    private let doings = Doings()
    /// 전한 것 가운데 마지막.
    private var told: Glance?
    private var next: World?
    private var wait: Task<Void, Never>?
    private var watch: Task<Void, Never>?
    var isFront = false

    init(_ computers: Computers) { self.computers = computers }

    /// 보고 있는 컴퓨터를 따라다닌다.
    func start() {
        watch = Task { [weak self, computers] in
            for await _ in Observations({ computers.plop.map(ObjectIdentifier.init) }) { self?.follow() }
        }
    }

    private func follow() {
        (told, next) = (nil, nil)
        guard let plop = computers.plop else { return Kept(trouble: .alone).write() }
        plop.shown = { [weak self] in self?.hear($0) }
    }

    /// 한꺼번에 몰려오는 소식은 2초로 묶는다. 위젯을 새로 그리는 횟수를 iOS 가 센다.
    private func hear(_ world: World) {
        next = world
        guard wait == nil else { return }
        wait = Task { [weak self] in
            try? await Task.sleep(for: .seconds(2))
            await self?.tell()
        }
    }

    /// 기다리던 것이 있으면 지금 전한다.
    func tell() async {
        wait?.cancel()
        wait = nil
        // 아직 한 번도 이어지지 않았으면 디스크의 옛 모습이다. 새것인 척하지 않는다
        guard let world = next, computers.plop?.isTold == true else { return }
        next = nil
        let glance = await Self.read(world)
        let isNew = told.map { !glance.looks(like: $0) } ?? true
        await Self.write(glance)
        if isNew {
            WidgetCenter.shared.reloadAllTimelines()
            if told?.asks.count != glance.asks.count { try? await UNUserNotificationCenter.current().setBadgeCount(glance.asks.count) }
        }
        told = glance
        await doings.hear(glance, isFront: isFront)
    }

    @concurrent private static func read(_ world: World) async -> Glance { Glance(world) }
    @concurrent private static func write(_ glance: Glance) async { Kept(glance).write() }

    /// 앱이 뒤로 간다. 밀어 넣어 줄 데가 없는 현황은 멈춘 모습으로 남지 않게 거둔다.
    func rest() async {
        isFront = false
        await tell()
        await doings.rest()
    }
}
