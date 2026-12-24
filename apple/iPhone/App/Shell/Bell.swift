import PlopGlance
import PlopScreens
import UserNotifications
import WidgetKit

/// 알림을 눌렀을 때와 앱을 보는 중에 온 알림.
/// iOS 는 아무 줄에서나 부르고, 다 됐다는 신호는 메인 줄에서만 받는다. 그래서 async 꼴 대신 신호를 직접 돌려준다.
nonisolated final class Bell: NSObject, UNUserNotificationCenterDelegate {
    private let opened: @MainActor @Sendable (Knock) -> Void

    init(_ opened: @escaping @MainActor @Sendable (Knock) -> Void) { self.opened = opened }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping () -> Void) {
        let content = response.notification.request.content
        let act = NoticeAct(rawValue: response.actionIdentifier)
        let isOpened = response.actionIdentifier == UNNotificationDefaultActionIdentifier || act == .view
        let knock = isOpened ? Knock(notice: content.userInfo) : nil
        let reply = act.flatMap { NoticeReply($0, content.userInfo, text: (response as? UNTextInputNotificationResponse)?.userText) }
        if act == .later { center.add(Self.again(content), withCompletionHandler: nil) }
        nonisolated(unsafe) let done = completionHandler
        nonisolated(unsafe) let shown = content
        Task { @MainActor [opened] in
            if let knock { opened(knock) }
            switch await reply?.give() {
            case .done: Self.spread()
            case .late: Self.note(say("이미 답한 확인이에요"), say("다른 곳에서 먼저 답했거나 시간이 지나 닫혔어요."), shown)
            case .failed(let why) where reply?.isAnswer == true: Self.note(say("답을 전하지 못했어요"), say("\(why.stopless). 앱을 열어 다시 답해 주세요."), shown)
            case .failed(let why): Self.note(say("전하지 못했어요"), say("\(why.stopless). 앱을 열어 다시 해 주세요."), shown)
            case nil: break
            }
            done()
        }
    }

    /// 앱을 보고 있으면 화면이 이미 말해 준다. 알림 센터에만 남긴다. 시험 알림과 앱이 스스로 띄운 말은 바로 보인다.
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification, withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        let note = notification.request
        let isPlain = note.identifier.hasPrefix(Self.mine) || note.content.userInfo["nid"] as? String == "test"
        completionHandler(isPlain ? [.banner, .list, .sound] : .list)
    }

    /// 10분 뒤에 똑같이 한 번 더.
    private static func again(_ content: UNNotificationContent) -> UNNotificationRequest {
        UNNotificationRequest(identifier: "later-\(UUID().uuidString)", content: content, trigger: UNTimeIntervalNotificationTrigger(timeInterval: 600, repeats: false))
    }

    /// 답했으니 위젯과 아이콘의 수에서도 뺀다.
    private static func spread() {
        WidgetCenter.shared.reloadAllTimelines()
        if let left = Kept.read()?.glance.asks.count { UNUserNotificationCenter.current().setBadgeCount(left, withCompletionHandler: nil) }
    }

    private static let mine = "note-"

    /// 답이 가지 못했거나 늦었다. 누르면 그 물음이 열린다.
    private static func note(_ title: String, _ body: String, _ content: UNNotificationContent) {
        let note = UNMutableNotificationContent()
        note.title = title
        note.body = body
        note.userInfo = content.userInfo
        note.threadIdentifier = content.threadIdentifier
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "\(mine)\(UUID().uuidString)", content: note, trigger: nil), withCompletionHandler: nil)
    }

    static func clear(_ names: [String]) async {
        guard !names.isEmpty else { return }
        let center = UNUserNotificationCenter.current()
        let gone = await center.deliveredNotifications().filter { names.contains($0.request.identifier) || names.contains($0.request.content.userInfo["nid"] as? String ?? "") }
        center.removeDeliveredNotifications(withIdentifiers: gone.map(\.request.identifier))
    }
}

private extension String {
    /// 뒤에 말을 이을 수 있게 끝의 마침표를 뗀다.
    var stopless: String { hasSuffix(".") ? String(dropLast()) : self }
}
