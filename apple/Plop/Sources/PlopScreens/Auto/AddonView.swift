import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 붙인 기능 하나: 켜고 끄기, 지금 하기, 말로 고치기, 지우기.
public struct AddonView: View {
    private let id: String
    @Environment(Plop.self) private var plop

    public init(_ id: String) { self.id = id }

    public var body: some View {
        Group {
            if let addon = plop.auto.addons.value?.first(where: { $0.id == id }) {
                AddonPage(addon: addon)
            } else {
                Leaf(say("내 기능"), .plain, back: say("내 기능"), width: Extent.reading) {
                    Loaded(plop.auto.addons) { _ in
                        Blank(say("이 기능은 이제 없어요"), .spark, sub: say("지운 기능은 30일 동안 휴지통에 있어요")).frame(maxHeight: .infinity, alignment: .top)
                    }
                }
            }
        }
        .environment(\.settingBack, say("내 기능"))
        .environment(\.isRising, true)
        .task { await plop.auto.addons.watch() }
    }
}

private struct AddonPage: View {
    let addon: Addon
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave
    @State private var isFixing = false

    var body: some View {
        SettingPage(addon.name, lead: addon.about) {
            SettingGroup {
                if let error = addon.error {
                    LongRow(say("문제"), error) { EmptyView() }
                } else {
                    SwitchRow(say("켜 두기"), Binding { addon.isOn } set: { plop.set(addon: addon.id, on: $0) })
                }
                if let when = addon.when { Row(say("언제"), note: when) }
            }
            if addon.canRun || addon.isBusy {
                SettingGroup(icons: true) {
                    Row(say("지금 하기"), .play, action: { plop.press(addon: addon.id, .run) }) {
                        if addon.isBusy { ProgressView().controlSize(.small).tint(Tone.faint) }
                    }
                    .disabled(addon.isBusy)
                }
            }
            // 앱에서 바로 고칠 수 없는 기능은 본체가 일로 맡긴다
            SettingGroup(say("말로 고치기"), hint: isFixing ? say("고치는 중이에요") : nil) {
                SayLine(say("평일 아침 8시로 바꿔 줘"), say("고치기")) { words in
                    isFixing = true
                    defer { isFixing = false }
                    return await plop.fix(addon: addon.id, words)
                }
            }
            if addon.canRemove, !Taste.isMac { SettingGroup { remove } }
            if Taste.isMac || Novel.addon.isIn { more }
        } tail: {
            if addon.canRemove, Taste.isMac { BarWord(say("삭제"), action: delete) }
        }
    }

    private var remove: some View {
        Button(role: .destructive, action: delete) {
            Text(say("기능 삭제")).tracking(0).type(.row).foregroundStyle(Tone.danger)
                .frame(maxWidth: .infinity, minHeight: Extent.touch, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
    }

    /// 지운 기능은 30일 동안 되살릴 수 있고, 바로 뜨는 알림에서 되돌릴 수 있다. 그래서 묻지 않는다.
    private func delete() {
        plop.press(addon: addon.id, .delete)
        leave?()
    }

    @ViewBuilder private var more: some View {
        let last = addon.last.map { last in [last.at.map { Moment.ago($0) }, last.text].compactMap(\.self).joined(separator: " · ") }
        let rights = addon.rights.isEmpty ? nil : addon.rights.joined(separator: ", ")
        if last != nil || addon.use != nil || rights != nil || addon.canEdit && addon.asked != nil {
            SettingFold {
                SettingGroup {
                    if let last { LongRow(say("지난번"), last) { EmptyView() } }
                    if let use = addon.use { LongRow(say("부르는 말"), use) { EmptyView() } }
                    if let rights { LongRow(say("쓰는 권한"), rights) { EmptyView() } }
                }
                if addon.canEdit, let asked = addon.asked { AddonPrompt(addon: addon.id, saved: asked) }
            }
        }
    }
}

/// 때마다 AI 에게 시키는 말. 고치면 저장 단추가 나온다.
private struct AddonPrompt: View {
    let addon: String
    let saved: String
    @Environment(Plop.self) private var plop
    @State private var text = ""
    @State private var isTyping = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SettingHead(say("시키는 말"))
            BookingWords(text: $text, isTyping: $isTyping, hint: say("때마다 AI 에게 시킬 말"))
            if said != saved {
                HStack(spacing: Space.small) {
                    Spacer(minLength: 0)
                    GlassButton(say("그대로 두기"), size: .small) { text = saved }
                    GlassButton(say("저장"), nil, .main, size: .small) { plop.set(addon: addon, prompt: said) }.disabled(said.isEmpty)
                }
            }
        }
        .onAppear { text = saved }
        .onChange(of: saved) { old, new in if text == old { text = new } }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
}
