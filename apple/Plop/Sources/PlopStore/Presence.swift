import Foundation
import PlopData
#if os(macOS)
import AppKit
#endif

/// 이 기기에서 plop 을 보고 있다는 기척. 보고 있는 동안에는 본체가 같은 소식을 다른 기기로 또 알리지 않는다.
///
///     plop.presence.look(thread)       스레드를 띄웠다
///     plop.presence.leave(thread)      그 스레드를 닫았다
public final class Presence {
    private let wire: Wire
    private var beat: Task<Void, Never>?
    private var thread: Int?
    /// 마지막으로 알린 것. 보고 있지 않으면 달라질 때만 알린다.
    private var told: Bool?

    init(_ wire: Wire) {
        self.wire = wire
    }

    public func look(_ thread: Int) { turn(to: thread) }

    /// 그새 다른 스레드를 띄웠으면 할 일이 없다.
    public func leave(_ thread: Int) { if self.thread == thread { turn(to: nil) } }

    private func turn(to new: Int?) {
        guard thread != new else { return }
        thread = new
        if beat != nil { Task { await tell(isNear) } }
    }

    /// 앱이 앞에 있는 동안. 본체는 1분 넘게 소식이 없으면 안 보는 것으로 친다.
    func start() {
        guard beat == nil else { return }
        beat = Task { [weak self] in
            while !Task.isCancelled, let tick = self?.tick {
                await tick()
                try? await Task.sleep(for: .seconds(30))
            }
        }
    }

    /// 앱이 뒤로 갔다. 이어져 있을 때만 알린다.
    func stop(saying: Bool) async {
        guard let beat else { return }
        beat.cancel()
        self.beat = nil
        if saying { await tell(false) }
    }

    private var tick: () async -> Void {
        { [weak self] in
            guard let self else { return }
            let now = isNear
            if now || told != false { await tell(now) }
        }
    }

    private func tell(_ isSeen: Bool) async {
        told = isSeen
        _ = try? await wire.tell(API.presence(device: Self.device, app: Self.app, isSeen: isSeen, thread: thread))
    }

    #if os(macOS)
    private static let app = "mac"
    /// 창이 앞에 있어도 자리를 비웠으면 보는 것이 아니다.
    private var isNear: Bool {
        guard NSApplication.shared.isActive, let any = CGEventType(rawValue: ~0) else { return false }
        return CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: any) < 60
    }
    #else
    private static let app = "ios"
    private var isNear: Bool { true }
    #endif

    /// 이 기기를 가리키는 이름. 처음 한 번 짓는다.
    private static var device: String {
        let key = "presence"
        if let known = UserDefaults.standard.string(forKey: key) { return known }
        let new = UUID().uuidString.lowercased()
        UserDefaults.standard.set(new, forKey: key)
        return new
    }
}
