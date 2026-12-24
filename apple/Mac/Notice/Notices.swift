import AppKit
import PlopData
import PlopScreens
import PlopStore
import UserNotifications

/// macOS 의 알림 센터. 무엇을 알릴지는 `Bell`(PlopStore)이 정하고, 여기는 띄우고 거두고 누른 것을 전하기만 한다.
/// 받아도 되는지는 여기서 묻지 않는다. 첫 실행과 설정에서 사람이 누를 때만 묻는다.
final class Notices: NSObject {
    nonisolated enum Press: Equatable {
        case deny, once, allow, retry, see, reply, close, did, later
        case pick(Int)

        /// 폰의 알림과 같은 이름이다.
        static let names: [String: Press] = [
            "HUB_DENY": .deny, "HUB_ONCE": .once, "HUB_ALLOW": .allow, "HUB_RETRY": .retry, "HUB_VIEW": .see,
            "HUB_MSG_TEXT": .reply, "HUB_CLOSE": .close, "HUB_DID": .did, "HUB_SNOOZE": .later,
        ]
        static let pick = "HUB_MSG_OPT_"

        init?(_ name: String) {
            if let press = Self.names[name] { self = press; return }
            guard name.hasPrefix(Self.pick), let at = Int(name.dropFirst(Self.pick.count)) else { return nil }
            self = .pick(at)
        }

        var name: String {
            if case .pick(let at) = self { return Self.pick + String(at) }
            return Self.names.first { $0.value == self }?.key ?? ""
        }
    }

    private let center = UNUserNotificationCenter.current()
    private let computers: Computers
    private let doors: Doors

    init(computers: Computers, doors: Doors) {
        self.computers = computers
        self.doors = doors
        super.init()
        center.delegate = self
        ready()
    }

    /// 단추 묶음을 알려 둔다. 고를 것은 물음마다 달라, 앱을 다시 켜도 떠 있는 알림의 단추가 남게 요즘 것은 적어 둔다.
    private func ready() {
        let asked = Picks.kept.map { name, words in
            UNNotificationCategory(identifier: name, actions: words.enumerated().map { Self.act(.pick($0), $1, .authenticationRequired) } + [Self.write], intentIdentifiers: [])
        }
        center.setNotificationCategories(Set(Chime.Buttons.allCases.map(Self.kind) + asked))
    }

    func post(_ chime: Chime, insteadOf old: [String] = []) {
        clear(old.filter { $0 != chime.name })
        let content = UNMutableNotificationContent()
        content.title = chime.title
        content.subtitle = chime.under
        content.body = chime.text
        content.categoryIdentifier = chime.buttons?.rawValue ?? ""
        if !chime.picks.isEmpty, let id = chime.info["msgID"] {
            content.categoryIdentifier = Picks.keep(chime.picks, of: id)
            ready()
        }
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
        center.removeDeliveredNotifications(withIdentifiers: names + names.map(Self.later))
        center.removePendingNotificationRequests(withIdentifiers: names + names.map(Self.later))
    }

    // MARK: 단추

    private static func kind(_ buttons: Chime.Buttons) -> UNNotificationCategory {
        let locked = UNNotificationActionOptions.authenticationRequired
        // 허용하고 거절하고 답하는 것은 이 Mac 의 일을 움직인다. 잠긴 화면 앞의 다른 사람이 누르지 못하게 잠금을 풀어야 눌린다
        let deny = act(.deny, say("거절"), [.authenticationRequired, .destructive])
        let acts: [UNNotificationAction] =
            switch buttons {
            case .ask: [deny, act(.once, say("이번만"), locked), act(.allow, say("허용"), locked)]
            case .two: [deny, act(.once, say("이번만 허용"), locked)]
            case .failed: [act(.retry, say("다시 하기"), locked), act(.see, say("보기"), .foreground)]
            case .done: [act(.see, say("결과 보기"), .foreground)]
            case .remind: [act(.did, say("다 했어요")), act(.later, say("10분 뒤"))]
            case .reply: [act(.see, say("자세히"), .foreground), act(.close, say("닫기")), write]
            }
        guard buttons == .ask || buttons == .two else { return UNNotificationCategory(identifier: buttons.rawValue, actions: acts, intentIdentifiers: []) }
        // 미리보기를 가려 두었으면 제목만 보인다
        return UNNotificationCategory(identifier: buttons.rawValue, actions: acts, intentIdentifiers: [], hiddenPreviewsBodyPlaceholder: say("내 차례예요"), options: .hiddenPreviewsShowTitle)
    }

    private static var write: UNNotificationAction {
        UNTextInputNotificationAction(
            identifier: Press.reply.name, title: say("직접 답하기"), options: .authenticationRequired, textInputButtonTitle: say("보내기"), textInputPlaceholder: say("답을 쓰세요"))
    }

    private static func act(_ press: Press, _ words: String, _ how: UNNotificationActionOptions = []) -> UNNotificationAction {
        UNNotificationAction(identifier: press.name, title: words, options: how)
    }

    private nonisolated static func later(_ name: String) -> String { name.hasSuffix("-later") ? name : "\(name)-later" }

    /// 누른 것을 한다. 답이 가지 못했으면 그렇다고 다시 알린다: 알림은 누르자마자 사라져 사람은 된 줄 안다.
    private func take(_ press: Press?, _ info: [String: String], _ words: String?) async {
        let (ask, message, job) = (Self.id(info["askID"]), Self.id(info["msgID"]), Self.id(info["jobID"]))
        guard let press, press != .see, let plop = computers.plop else {
            if let knock = Knock(notice: info) { doors.take(knock) } else { doors.go() }
            if let message { await computers.plop?.seen(message: message) }
            return
        }
        // 답하는 말인지(무엇을 다시 해 달라고 할지)
        var isAnswer = true
        let end: Answered
        switch press {
        case .deny, .once, .allow:
            guard let ask else { return doors.go() }
            end = await plop.answer(ask: ask, press == .deny ? .deny : .allow(press == .once ? .once : .asTold))
        case .reply:
            guard let message, let words, words.contains(where: { !$0.isWhitespace }) else { return }
            end = await plop.answer(message: message, words)
        case .pick(let at):
            guard let message else { return }
            end = await plop.answer(message: message, option: at)
        case .retry:
            guard let job else { return }
            (isAnswer, end) = (false, await plop.again(job: job))
        case .did where info["open"]?.hasPrefix("mine:") == true:
            guard let todo = Self.id(info["open"].map { String($0.dropFirst(5).drop { !$0.isNumber }) }) else { return }
            (isAnswer, end) = (false, await plop.finish(todo: todo))
        case .did, .close:
            if let message { await plop.seen(message: message) }
            return
        case .see, .later: return
        }
        switch end {
        case .done: break
        case .late:
            post(Chime(ask == nil ? say("이미 답한 물음이에요") : say("이미 답한 확인이에요"), say("다른 곳에서 먼저 답했거나 시간이 지나 닫혔어요."), info))
        case .failed(let why):
            let why = why.hasSuffix(".") ? String(why.dropLast()) : why
            post(isAnswer
                ? Chime(say("답을 전하지 못했어요"), say("\(why). 앱을 열어 다시 답해 주세요."), info)
                : Chime(say("전하지 못했어요"), say("\(why). 앱을 열어 다시 해 주세요."), info))
        }
    }

    private static func id(_ text: String?) -> Int? { text.flatMap { Int($0) } }

    /// 요즘 물음에 달렸던 고를 것.
    private enum Picks {
        private static let key = "notices.picks", most = 20

        static var kept: [String: [String]] { UserDefaults.standard.dictionary(forKey: key) as? [String: [String]] ?? [:] }

        /// 단추에 들어갈 만큼만 줄여 적고, 그 묶음의 이름을 준다. 넷보다 많으면 글로 답한다.
        static func keep(_ words: [String], of id: String) -> String {
            let name = "HUB_MSG_\(id)"
            var all = kept
            all[name] = words.prefix(4).map { String($0.prefix(24)) }
            func number(_ name: String) -> Int { Int(name.dropFirst(8)) ?? 0 }
            for old in all.keys.sorted(by: { number($0) < number($1) }).dropLast(most) { all[old] = nil }
            UserDefaults.standard.set(all, forKey: key)
            return name
        }
    }
}

private extension Chime {
    init(_ title: String, _ text: String, _ info: [String: String]) {
        self.init(name: "answer-\(info["askID"] ?? info["msgID"] ?? info["jobID"] ?? "")", title: title, text: text, buttons: nil, pops: true, sound: nil, pile: "ask", info: info)
    }
}

extension Notices: UNUserNotificationCenterDelegate {
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping () -> Void) {
        let press = Press(response.actionIdentifier), isGone = response.actionIdentifier == UNNotificationDismissActionIdentifier
        let info = response.notification.request.content.userInfo as? [String: String] ?? [:]
        let words = (response as? UNTextInputNotificationResponse)?.userText
        if press == .later {
            // 같은 알림을 10분 뒤에 한 번 더
            let asked = response.notification.request
            center.add(UNNotificationRequest(identifier: Self.later(asked.identifier), content: asked.content, trigger: UNTimeIntervalNotificationTrigger(timeInterval: 600, repeats: false)))
        }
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
