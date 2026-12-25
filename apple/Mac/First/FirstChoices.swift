import PlopData
import PlopScreens
import PlopStore
import SwiftUI

/// 처음 안내에서 정한 것. 모두 처음부터 값이 있어 바로 시작해도 된다.
@Observable final class FirstChoices {
    struct Folder: Identifiable, Equatable {
        let path: String
        var isOn = true

        init(_ url: URL) {
            let path = url.path(percentEncoded: false)
            self.path = path.count > 1 && path.hasSuffix("/") ? String(path.dropLast()) : path
        }

        var id: String { path }
        var name: String { (path as NSString).lastPathComponent }
        var shown: String { (path as NSString).abbreviatingWithTildeInPath }
    }

    var folders: [Folder] = []
    /// 고르지 않았으면 본체가 정해 둔 것.
    var level: Level?
    /// 알림을 받을까. 시스템이 이미 물었으면 nil 이고 줄도 없다.
    var tells: Bool?
    var isAwake = true
    var steps = Taste.Steps.folded
    private(set) var isBusy = false

    func add(_ url: URL) {
        let new = Folder(url)
        if let i = folders.firstIndex(where: { $0.path == new.path }) { folders[i].isOn = true } else { folders.append(new) }
    }

    /// 정한 것을 모두 넣고 안내를 마친다. 시스템의 물음은 이때 한 번만 뜬다.
    func start(_ plop: Plop) async {
        guard !isBusy else { return }
        isBusy = true
        let allows = tells == true ? await Permit.ask() == .on : nil
        await plop.settings.permission.settle()
        plop.finishFirstRun(level: level ?? plop.settings.permission.value?.level ?? .basic, allowsNotice: allows)
        plop.set(awake: isAwake)
        UserDefaults.standard.set(steps.rawValue, forKey: Taste.Key.steps)
        plop.set(depth: steps == .open ? .pro : .easy)
        var made = 0
        // 안 되면 까닭은 가게가 짧은 알림으로 말한다
        for folder in folders where folder.isOn { if await plop.start(project: folder.name, on: .folder(folder.path)) { made += 1 } }
        plop.remark(made > 0 ? say("프로젝트 \(made)개를 이어 두었어요") : say("시작했어요"))
        plop.pens[.home].isTyping = true
        isBusy = false
    }
}
