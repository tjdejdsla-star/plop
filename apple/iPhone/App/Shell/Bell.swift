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
        let reply = (isOpened ? .view : act).flatMap { NoticeReply($0, content.userInfo, text: (response as? UNTextInputNotificationResponse)?.userText) }
        if act == .later { center.add(Self.again(content), withCompletionHandler: nil) }
        nonisolated(unsafe) let done = completionHandler
        nonisolated(unsafe) let shown = content
        Task { @MainActor [opened] in
            if let knock { opened(knock) }
            // 열어 본 것은 화면부터 뜨게 하고, 읽었다는 말은 그 뒤에 보낸다
            if isOpened { done() }
            if let reply {
                let end = await reply.give()
                if !reply.isQuiet { Self.tell(end, of: reply, shown) }
            }
            if !isOpened { done() }
        }
    }

    private static func tell(_ end: NoticeReply.End, of reply: NoticeReply, _ content: UNNotificationContent) {
        switch end {
        case .done: spread()
        case .late: note(reply.isWord ? say("이미 답한 물음이에요") : say("이미 답한 확인이에요"), say("다른 곳에서 먼저 답했거나 시간이 지나 닫혔어요."), content)
        case .failed(let why) where reply.isAnswer: note(say("답을 전하지 못했어요"), say("\(why.stopless). 앱을 열어 다시 답해 주세요."), content)
        case .failed(let why): note(say("전하지 못했어요"), say("\(why.stopless). 앱을 열어 다시 해 주세요."), content)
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
        let name = later(content.userInfo["nid"] as? String ?? UUID().uuidString)
        return UNNotificationRequest(identifier: name, content: content, trigger: UNTimeIntervalNotificationTrigger(timeInterval: 600, repeats: false))
    }

    /// 답했으니 위젯과 아이콘의 수에서도 뺀다.
    private static func spread() {
        WidgetCenter.shared.reloadAllTimelines()
        if let left = Kept.read()?.glance.asks.count { UNUserNotificationCenter.current().setBadgeCount(left, withCompletionHandler: nil) }
    }

    private static let mine = "note-"
    private static func later(_ name: String) -> String { "later-\(name)" }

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
        // 그사이 다른 데서 끝냈으면 10분 뒤에 다시 울리지 않는다
        center.removePendingNotificationRequests(withIdentifiers: names.map(later))
    }
}

private nonisolated extension String {
    /// 뒤에 말을 이을 수 있게 끝의 마침표를 뗀다.
    var stopless: String { hasSuffix(".") ? String(dropLast()) : self }
}
