import PlopScreens
import UserNotifications

/// 알림을 눌렀을 때와 앱을 보는 중에 온 알림.
/// iOS 는 아무 줄에서나 부르고, 다 됐다는 신호는 메인 줄에서만 받는다. 그래서 async 꼴 대신 신호를 직접 돌려준다.
nonisolated final class Bell: NSObject, UNUserNotificationCenterDelegate {
    private let opened: @MainActor @Sendable (Knock) -> Void

    init(_ opened: @escaping @MainActor @Sendable (Knock) -> Void) { self.opened = opened }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping () -> Void) {
        let knock = response.actionIdentifier == UNNotificationDefaultActionIdentifier ? Knock(notice: response.notification.request.content.userInfo) : nil
        nonisolated(unsafe) let done = completionHandler
        Task { @MainActor [opened] in
            if let knock { opened(knock) }
            done()
        }
    }

    /// 앱을 보고 있으면 화면이 이미 말해 준다. 알림 센터에만 남긴다.
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification, withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler(.list)
    }

    static func clear(_ names: [String]) async {
        guard !names.isEmpty else { return }
        let center = UNUserNotificationCenter.current()
        let gone = await center.deliveredNotifications().filter { names.contains($0.request.identifier) || names.contains($0.request.content.userInfo["nid"] as? String ?? "") }
        center.removeDeliveredNotifications(withIdentifiers: gone.map(\.request.identifier))
    }
}
