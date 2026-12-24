import UserNotifications

/// 알림의 단추. 이름은 본체와 맞춘 약속이라 바꾸지 않는다.
public nonisolated enum NoticeAct: String, CaseIterable, Sendable {
    case allow = "HUB_ALLOW", once = "HUB_ONCE", deny = "HUB_DENY"
    /// 글이나 말로 답하기.
    case say = "HUB_MSG_TEXT"
    case close = "HUB_CLOSE"
    case did = "HUB_DID", later = "HUB_SNOOZE"
    case retry = "HUB_RETRY", view = "HUB_VIEW"

    /// 단추 하나. 허용하고 거절하고 시키는 것은 잠금을 풀어야 된다.
    fileprivate func button(on kind: NoticeKind) -> UNNotificationAction {
        switch self {
        case .allow: UNNotificationAction(identifier: rawValue, title: PlopGlance.say("허용"), options: .authenticationRequired)
        case .once: UNNotificationAction(identifier: rawValue, title: kind == .askTwo ? PlopGlance.say("이번만 허용") : PlopGlance.say("이번만"), options: .authenticationRequired)
        case .deny: UNNotificationAction(identifier: rawValue, title: PlopGlance.say("거절"), options: [.authenticationRequired, .destructive])
        case .say:
            UNTextInputNotificationAction(
                identifier: rawValue, title: PlopGlance.say("직접 답하기"), options: .authenticationRequired, textInputButtonTitle: PlopGlance.say("보내기"),
                textInputPlaceholder: PlopGlance.say("답을 쓰세요"))
        case .close: UNNotificationAction(identifier: rawValue, title: PlopGlance.say("닫기"))
        case .did: UNNotificationAction(identifier: rawValue, title: PlopGlance.say("다 했어요"))
        case .later: UNNotificationAction(identifier: rawValue, title: PlopGlance.say("10분 뒤"))
        case .retry: UNNotificationAction(identifier: rawValue, title: PlopGlance.say("다시 하기"), options: .authenticationRequired)
        case .view:
            UNNotificationAction(
                identifier: rawValue, title: kind == .done ? PlopGlance.say("결과 보기") : kind == .message ? PlopGlance.say("자세히") : PlopGlance.say("보기"), options: .foreground)
        }
    }
}

/// 알림의 종류. 본체는 종류의 이름만 보내고, 어떤 단추를 달지는 앱이 정한다.
public nonisolated enum NoticeKind: String, CaseIterable, Sendable {
    case ask = "HUB_ASK"
    /// "이번만"이 따로 없는 물음.
    case askTwo = "HUB_ASK_TWO"
    case message = "HUB_MSG_TEXT_ONLY"
    case remind = "HUB_REMIND"
    case failed = "HUB_FAILED"
    case done = "HUB_DONE"

    /// 배너를 늘였을 때 위에서부터 보이는 차례.
    public var acts: [NoticeAct] {
        switch self {
        case .ask: [.deny, .once, .allow]
        case .askTwo: [.deny, .once]
        case .message: [.view, .close, .say]
        case .remind: [.did, .later]
        case .failed: [.retry, .view]
        case .done: [.view]
        }
    }

    /// 앱이 켜질 때 한 번 알려 두는 것 모두.
    public static var all: Set<UNNotificationCategory> {
        Set(
            allCases.map { kind in
                #if os(iOS)
                // 잠금 화면에서 내용을 가려 두었을 때 보이는 말
                UNNotificationCategory(
                    identifier: kind.rawValue, actions: kind.acts.map { $0.button(on: kind) }, intentIdentifiers: [], hiddenPreviewsBodyPlaceholder: kind.hidden,
                    options: .hiddenPreviewsShowTitle)
                #else
                UNNotificationCategory(identifier: kind.rawValue, actions: kind.acts.map { $0.button(on: kind) }, intentIdentifiers: [])
                #endif
            })
    }

    private var hidden: String {
        switch self {
        case .ask, .askTwo: say("내 차례예요")
        default: ""
        }
    }
}
