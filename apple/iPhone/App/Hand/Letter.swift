import MessageUI
import PlopData
import PlopScreens

/// 문자와 메일. 글을 채운 시스템의 창까지만 열고, 보내는 것은 사람이 누른다.
final class Letter: NSObject, MFMessageComposeViewControllerDelegate, MFMailComposeViewControllerDelegate {
    private var done: CheckedContinuation<String, Never>?

    func message(_ wish: Wish) async throws -> Hand.Done {
        guard MFMessageComposeViewController.canSendText() else { throw Hand.Cannot(say("이 기기에서는 문자를 보낼 수 없어요")) }
        let view = MFMessageComposeViewController()
        view.recipients = wish.list("to")
        view.body = wish["body"]
        view.messageComposeDelegate = self
        guard try await show(view) == "sent" else { throw Hand.Cannot(say("문자를 보내지 않았어요")) }
        return .init(say("문자를 보냈어요"), ["result": "sent"])
    }

    func mail(_ wish: Wish) async throws -> Hand.Done {
        guard MFMailComposeViewController.canSendMail() else { return try await otherMail(wish) }
        let view = MFMailComposeViewController()
        view.setToRecipients(wish.list("to"))
        view.setCcRecipients(wish.list("cc"))
        view.setSubject(wish["subject"] ?? "")
        view.setMessageBody(wish["body"] ?? "", isHTML: false)
        view.mailComposeDelegate = self
        switch try await show(view) {
        case "sent": return .init(say("메일을 보냈어요"), ["result": "sent"])
        case "saved": return .init(say("메일을 임시 보관함에 두었어요"), ["result": "saved"])
        default: throw Hand.Cannot(say("메일을 보내지 않았어요"))
        }
    }

    /// 메일 앱에 계정이 없으면 기본으로 쓰는 다른 메일 앱에 글을 채워 연다.
    private func otherMail(_ wish: Wish) async throws -> Hand.Done {
        var link = URLComponents()
        link.scheme = "mailto"
        link.path = wish.list("to").joined(separator: ",")
        link.queryItems = [URLQueryItem(name: "subject", value: wish["subject"] ?? ""), URLQueryItem(name: "body", value: wish["body"] ?? "")]
        guard let url = link.url, await UIApplication.shared.open(url) else { throw Hand.Cannot(say("이 기기에서는 메일을 보낼 수 없어요")) }
        return .init(say("메일 앱에 글을 채워 열었어요"), ["result": "opened"])
    }

    static func shortcut(_ wish: Wish) async throws -> Hand.Done {
        guard let name = wish["name"], var link = URLComponents(string: "shortcuts://run-shortcut") else { throw Hand.Cannot(say("어떤 단축어인지 적혀 있지 않아요")) }
        link.queryItems = [URLQueryItem(name: "name", value: name)]
        if let input = wish["input"] { link.queryItems? += [URLQueryItem(name: "input", value: "text"), URLQueryItem(name: "text", value: input)] }
        guard let url = link.url, await UIApplication.shared.open(url) else { throw Hand.Cannot(say("단축어 앱을 열지 못했어요")) }
        return .init(say("‘\(name)’ 단축어를 열었어요"), ["result": "opened"])
    }

    // MARK: 창

    private func show(_ view: UIViewController) async throws -> String {
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
        guard var top = scene?.keyWindow?.rootViewController else { throw Hand.Cannot(say("쓰는 창을 열지 못했어요")) }
        while let next = top.presentedViewController { top = next }
        return await withCheckedContinuation { waiting in
            done = waiting
            top.present(view, animated: true)
        }
    }

    private func close(_ view: UIViewController, _ result: String) {
        view.dismiss(animated: true)
        done?.resume(returning: result)
        done = nil
    }

    func messageComposeViewController(_ view: MFMessageComposeViewController, didFinishWith result: MessageComposeResult) {
        close(view, result == .sent ? "sent" : "cancelled")
    }

    func mailComposeController(_ view: MFMailComposeViewController, didFinishWith result: MFMailComposeResult, error: (any Error)?) {
        close(view, result == .sent ? "sent" : result == .saved ? "saved" : "cancelled")
    }
}
