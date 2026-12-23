import PlopGlance
import SwiftUI
import UIKit

/// 공유 메뉴에서 plop 을 골랐을 때의 창. 모양과 하는 일은 PlopGlance 에 있다.
final class ShareView: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        let sharing = Sharing { [weak self] in self?.extensionContext?.completeRequest(returningItems: nil) }
        let inside = UIHostingController(rootView: ShareSheet(sharing))
        addChild(inside)
        inside.view.frame = view.bounds
        inside.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(inside.view)
        inside.didMove(toParent: self)
        let items = extensionContext?.inputItems.compactMap { $0 as? NSExtensionItem } ?? []
        Task { await sharing.take(items) }
    }
}
