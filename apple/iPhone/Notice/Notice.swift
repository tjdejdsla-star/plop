import PlopGlance
import UserNotifications

/// 잠긴 알림을 폰에서 연다. 30초 안에 못 채우면 그때까지 채운 것을 보인다.
nonisolated final class Notice: UNNotificationServiceExtension {
    /// iOS 는 부르는 일과 시간이 다 됐다는 일을 서로 다른 줄에서 알린다.
    private let desk = Desk()

    override func didReceive(_ request: UNNotificationRequest, withContentHandler done: @escaping (UNNotificationContent) -> Void) {
        guard let content = request.content.mutableCopy() as? UNMutableNotificationContent else { return done(request.content) }
        let envelope = Envelope(request.content.userInfo)
        envelope.fill(content)
        desk.start(content, done)
        Task { [desk] in desk.finish(with: await envelope.picture()) }
    }

    override func serviceExtensionTimeWillExpire() { desk.finish(with: nil) }
}

/// 채우던 알림 하나. 한 번만 넘긴다.
private nonisolated final class Desk: @unchecked Sendable {
    private let lock = NSLock()
    private var waiting: (content: UNMutableNotificationContent, done: (UNNotificationContent) -> Void)?

    func start(_ content: UNMutableNotificationContent, _ done: @escaping (UNNotificationContent) -> Void) {
        lock.withLock { waiting = (content, done) }
    }

    func finish(with picture: UNNotificationAttachment?) {
        let ready = lock.withLock {
            defer { waiting = nil }
            return waiting
        }
        guard let ready else { return }
        if let picture { ready.content.attachments = [picture] }
        ready.done(ready.content)
    }
}
