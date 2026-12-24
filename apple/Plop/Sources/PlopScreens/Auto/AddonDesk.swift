#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 붙인 기능 하나: 언제, 하는 일, 지난 기록, 말로 고치기.
struct AddonDesk: View {
    private let id: String
    @Environment(Plop.self) private var plop

    init(_ id: String) { self.id = id }

    var body: some View {
        if let addon = plop.auto.addons.value?.first(where: { $0.id == id }) {
            page(addon).id(id)
        } else {
            DeskBlank(plop.auto.addons.value == nil ? say("불러오는 중이에요") : say("지운 자동화예요"))
        }
    }

    private func page(_ addon: Addon) -> some View {
        DeskDoc(addon.name) {
            if addon.canRun || addon.isBusy { DeskRun(isBusy: addon.isBusy) { plop.press(addon: addon.id, .run) } }
            if addon.canRemove { DeskMore { [[MenuItem(say("지우기"), .trash, isDanger: true) { plop.press(addon: addon.id, .delete) }]] } }
        } main: {
            DeskRows {
                if let when = addon.when { DeskFact(say("언제"), when) }
                if let error = addon.error {
                    DeskTell(say("문제"), error)
                } else if !addon.isOn {
                    DeskFact(say("상태"), say("꺼 둠"))
                }
            }
            if addon.canEdit, let asked = addon.asked, !asked.isEmpty {
                DeskDuty(asked) { new in
                    plop.set(addon: addon.id, prompt: new)
                    return true
                }
            } else if let about = addon.about {
                DeskDuty(about)
            }
            if let last = addon.last, let at = last.at {
                DeskRows(say("지난 기록")) { DeskPast(at: at, text: last.text ?? (last.isGood ? say("했어요") : say("끝내지 못했어요"))) }
            }
            if addon.use != nil || !addon.rights.isEmpty {
                DeskFold(say("더 보기")) {
                    if let use = addon.use { DeskTell(say("부르는 말"), use) }
                    if !addon.rights.isEmpty { DeskTell(say("쓰는 권한"), addon.rights.joined(separator: ", ")) }
                }
            }
        } dock: {
            if addon.canEdit { DeskAsk(say("평일 아침 8시로 바꿔 줘")) { await plop.fix(addon: addon.id, $0) } }
        }
    }
}
#endif
