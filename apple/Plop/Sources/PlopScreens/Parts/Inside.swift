#if os(iOS)
import SafariServices
#endif
import SwiftUI

/// 앱을 떠나지 않고 보는 웹 주소(메모의 원본, 찾아 온 것). Mac 과 웹이 아닌 주소는 시스템에 맡긴다.
enum Inside {
    static func open(_ url: URL, or system: OpenURLAction) {
        #if os(iOS)
        if ["http", "https"].contains(url.scheme?.lowercased()), let top {
            top.present(SFSafariViewController(url: url), animated: true)
            return
        }
        #endif
        system(url)
    }

    #if os(iOS)
    /// 맨 위에 떠 있는 화면.
    private static var top: UIViewController? {
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
        var top = scene?.keyWindow?.rootViewController
        while let next = top?.presentedViewController, !next.isBeingDismissed { top = next }
        return top
    }
    #endif
}
