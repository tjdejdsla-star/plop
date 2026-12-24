import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 나를 기억하기와, 내가 붙인 기능들.
struct AddonList: View {
    @Environment(Plop.self) private var plop
    @Environment(\.here) private var here
    @Environment(\.go) private var go
    /// 방금 붙인 줄.
    @State private var lit: String?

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
            brains
        }
        .padding(.top, Space.tight)
        .task { await plop.auto.brains.watch() }
        .task(id: plop.auto.arrived) { await light() }
    }

    private func light() async {
        guard let new = plop.auto.arrived else { return }
        withAnimation(.easeOut(duration: 0.2)) { lit = new }
        try? await Task.sleep(for: .milliseconds(1800))
        withAnimation(.easeOut(duration: 0.6)) { lit = nil }
        plop.auto.arrived = nil
    }

    @ViewBuilder private var brains: some View {
        let used = plop.auto.brains.value?.filter(\.isUsed) ?? []
        if !used.isEmpty {
            SettingFold {
                SettingGroup(say("plop 의 AI 를 쓰는 프로그램")) {
                    ForEach(used) { one in
                        Row(one.name.isEmpty ? say("이름 없는 프로그램") : one.name, sub: one.line) { EmptyView() } tail: {
                            if let ai = one.ai { EngineDot(ai.dot) }
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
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
        .background(lit == addon.id ? Tone.well : .clear)
        .slides(addon.name, inset: 0) { slides(addon) }
        .heldMenu {
            [
                [
                    addon.canRun ? MenuItem(say("지금 하기"), .play) { plop.press(addon: addon.id, .run) } : nil,
                    addon.canRemove ? MenuItem(say("삭제"), .trash, isDanger: true) { plop.press(addon: addon.id, .delete) } : nil,
                ].compactMap(\.self),
            ]
        }
    }

    private func slides(_ addon: Addon) -> [SlideAct] {
        guard !addon.isBusy else { return [] }
        return [
            addon.canRun ? SlideAct(say("지금 하기"), .play) { plop.press(addon: addon.id, .run) } : nil,
            addon.canRemove ? SlideAct(say("삭제"), .trash, isDanger: true) { plop.press(addon: addon.id, .delete) } : nil,
        ].compactMap(\.self)
    }
}

extension Brain {
    /// "오늘 12번 · 평균 3초 · 실패 1번"
    var line: String {
        let pace = pace.flatMap { $0 <= 0 ? nil : $0 < 1 ? say("평균 1초 안") : say("평균 \(Int($0.rounded()))초") }
        return [say("오늘 \(calls)번"), pace, fails > 0 ? say("실패 \(fails)번") : nil].compactMap(\.self).joined(separator: " · ")
    }
}

extension Addon {
    /// 지금 눌러서 할 수 있나. 도구는 부를 때만 일한다.
    var canRun: Bool { isOn && !isTool && error == nil && !isBusy }
}
