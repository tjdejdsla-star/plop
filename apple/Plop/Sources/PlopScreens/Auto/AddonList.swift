import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 나를 기억하기와, 내가 붙인 기능들.
struct AddonList: View {
    @Environment(Plop.self) private var plop
    @Environment(\.here) private var here
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: SettingGap.between) {
            SettingGroup { Row(say("나를 기억하기"), opens: true, action: { go(.settings(.me)) }) }
            SettingLoaded(plop.auto.addons) { all in
                let mine = all.filter { !$0.isBuiltIn }
                SettingGroup {
                    if mine.isEmpty { none }
                    ForEach(mine) { row($0) }
                    // Mac 은 머리의 + 가 같은 일을 한다
                    if mine.isEmpty, !Taste.isMac { add }
                }
                .padding(.top, pick(0, 8))
                if !mine.isEmpty, !Taste.isMac { SettingGroup { add } }
            }
        }
        .padding(.top, Space.tight)
    }

    private var none: some View {
        Text(say("plop 에 나만 쓰는 일을 붙여 보세요. 예: 평일 아침 메일에서 가족 연락만 골라 알려 주기"))
            .type(.value).foregroundStyle(Tone.muted)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Space.row)
            .padding(.vertical, Space.large)
    }

    private var add: some View { Row(say("기능 붙이기"), .plus, opens: true, action: { go(.plan(PlanView.new)) }) }

    private func row(_ addon: Addon) -> some View {
        KnobRow(
            addon.name, sub: addon.error, chosen: here == .addon(addon.id),
            // 고장 난 기능은 켜고 끌 수 없다
            addon.error == nil ? Binding { addon.isOn } set: { plop.set(addon: addon.id, on: $0) } : nil, isBusy: addon.isBusy
        ) { go(.addon(addon.id)) }
        .heldMenu {
            [
                [
                    addon.canRun ? MenuItem(say("지금 하기"), .play) { plop.press(addon: addon.id, .run) } : nil,
                    addon.canRemove ? MenuItem(say("삭제"), .trash) { plop.press(addon: addon.id, .delete) } : nil,
                ].compactMap(\.self),
            ]
        }
    }
}

extension Addon {
    /// 지금 눌러서 할 수 있나. 도구는 부를 때만 일한다.
    var canRun: Bool { isOn && !isTool && error == nil && !isBusy }
}
