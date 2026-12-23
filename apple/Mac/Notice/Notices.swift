import AppKit
import PlopData
import PlopScreens
import PlopStore
import UserNotifications

/// macOS 의 알림 센터. 무엇을 알릴지는 `Bell`(PlopStore)이 정하고, 여기는 띄우고 거두고 누른 것을 전하기만 한다.
/// 받아도 되는지는 여기서 묻지 않는다. 첫 실행과 설정에서 사람이 누를 때만 묻는다.
final class Notices: NSObject {
    nonisolated enum Press: String { case deny = "HUB_DENY", once = "HUB_ONCE", allow = "HUB_ALLOW", retry = "HUB_RETRY", see = "HUB_SEE", reply = "HUB_REPLY" }

    private let center = UNUserNotificationCenter.current()
    private let computers: Computers
    private let doors: Doors

    init(computers: Computers, doors: Doors) {
        self.computers = computers
        self.doors = doors
        super.init()
        center.delegate = self
        center.setNotificationCategories(Set(Chime.Buttons.allCases.map(Self.kind)))
    }

    func post(_ chime: Chime, insteadOf old: [String] = []) {
        clear(old.filter { $0 != chime.name })
        let content = UNMutableNotificationContent()
        content.title = chime.title
        content.body = chime.text
        content.categoryIdentifier = chime.buttons?.rawValue ?? ""
        content.threadIdentifier = chime.pile
        content.userInfo = chime.info
        content.interruptionLevel = chime.pops ? .active : .passive
        if let sound = chime.sound { content.sound = Self.has(sound) ? UNNotificationSound(named: .init(sound)) : .default }
        center.add(UNNotificationRequest(identifier: chime.name, content: content, trigger: nil))
    }

    /// 물소리는 켤 때 떼어 둔다(`Bells`). 아직 없으면 macOS 의 소리로.
    private static func has(_ sound: String) -> Bool {
        FileManager.default.fileExists(atPath: URL.libraryDirectory.appending(path: "Sounds/\(sound)").path(percentEncoded: false))
    }

    func clear(_ names: [String]) {
        guard !names.isEmpty else { return }
        center.removeDeliveredNotifications(withIdentifiers: names)
        center.removePendingNotificationRequests(withIdentifiers: names)
    }

    // MARK: 단추

    private static func kind(_ buttons: Chime.Buttons) -> UNNotificationCategory {
        let acts: [UNNotificationAction] =
            switch buttons {
            // 잠긴 화면 앞의 다른 사람이 허용하지 못하게, 허용하는 쪽은 잠금을 풀어야 눌린다
            case .ask: [act(.deny, say("거절")), act(.once, say("이번만"), [.authenticationRequired]), act(.allow, say("허용"), [.authenticationRequired])]
            case .two: [act(.deny, say("거절")), act(.once, say("이번만 허용"), [.authenticationRequired])]
            case .failed: [act(.retry, say("다시 하기")), act(.see, say("보기"), [.foreground])]
            case .done: [act(.see, say("결과 보기"), [.foreground])]
            case .reply: [UNTextInputNotificationAction(identifier: Press.reply.rawValue, title: say("직접 답하기"), options: [.authenticationRequired], textInputButtonTitle: say("보내기"), textInputPlaceholder: say("답을 적어 주세요"))]
            }
        return UNNotificationCategory(identifier: buttons.rawValue, actions: acts, intentIdentifiers: [])
    }

    private static func act(_ press: Press, _ words: String, _ how: UNNotificationActionOptions = []) -> UNNotificationAction {
        UNNotificationAction(identifier: press.rawValue, title: words, options: how)
    }

    /// 누른 것을 한다. 답이 가지 못했으면 그렇다고 다시 알린다: 알림은 누르자마자 사라져 사람은 된 줄 안다.
    private func take(_ press: Press?, _ info: [String: String], _ words: String?) async {
        guard let press, press != .see, let plop = computers.plop else {
            if let knock = Knock(notice: info) { doors.take(knock) } else { doors.go() }
            return
        }
        let end: Answered
        switch (press, info["askID"].flatMap { Int($0) }, info["msgID"].flatMap { Int($0) }, info["jobID"].flatMap { Int($0) }) {
        case (.deny, let ask?, _, _): end = await plop.answer(ask: ask, .deny)
        case (.once, let ask?, _, _): end = await plop.answer(ask: ask, .allow(.once))
        case (.allow, let ask?, _, _): end = await plop.answer(ask: ask, .allow(.asTold))
        case (.reply, _, let message?, _): end = await plop.answer(message: message, words ?? "")
        case (.retry, _, _, let job?): return plop.retry(job: job)
        default: return doors.go()
        }
        switch end {
        case .done: break
        case .late: post(Chime(say("이미 답한 물음이에요"), say("다른 곳에서 먼저 답했거나 시간이 지나 닫혔어요"), info))
        case .failed(let why): post(Chime(say("답을 전하지 못했어요"), why, info))
        }
    }
}

private extension Chime {
    init(_ title: String, _ text: String, _ info: [String: String]) {
        self.init(name: "answer-\(info["askID"] ?? info["msgID"] ?? "")", title: title, text: text, buttons: nil, pops: true, sound: nil, pile: "ask", info: info)
    }
}

extension Notices: UNUserNotificationCenterDelegate {
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping () -> Void) {
        let press = Press(rawValue: response.actionIdentifier), isGone = response.actionIdentifier == UNNotificationDismissActionIdentifier
        let info = response.notification.request.content.userInfo as? [String: String] ?? [:]
        let words = (response as? UNTextInputNotificationResponse)?.userText
        nonisolated(unsafe) let done = completionHandler
        Task { @MainActor in
            if !isGone { await take(press, info, words) }
            done()
        }
    }

    /// 앱이 앞에 있어도 띄울 것은 띄운다. 띄울지 말지는 `Bell` 이 이미 정했다.
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification, withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler(notification.request.content.interruptionLevel == .passive ? .list : [.banner, .list, .sound])
    }
}
