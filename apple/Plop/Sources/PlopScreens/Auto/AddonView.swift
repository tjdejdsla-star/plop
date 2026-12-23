import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 붙인 기능 하나: 켜고 끄기, 지금 하기, 말로 고치기, 시키는 말, 지우기.
public struct AddonView: View {
    private let id: String
    @Environment(Plop.self) private var plop
    @Environment(\.leave) private var leave

    public init(_ id: String) { self.id = id }

    public var body: some View {
        Leaf(sayOne("내 기능"), width: Extent.reading) {
            Loaded(plop.auto.addons) { all in
                if let addon = all.first(where: { $0.id == id }) {
                    AddonPage(addon: addon)
                } else {
                    Blank(say("이 기능은 이제 없어요"), .spark, sub: say("지운 기능은 30일 동안 휴지통에 있어요")).frame(maxHeight: .infinity, alignment: .top)
                }
            }
        } tail: {
            if plop.auto.addons.value?.first(where: { $0.id == id })?.canRemove == true {
                BarMenu(.dots, say("더 보기")) {
                    [[
                        MenuItem(say("지우기"), .trash) {
                            plop.press(addon: id, .delete)
                            leave?()
                        }
                    ]]
                }
            }
        }
    }
}

private struct AddonPage: View {
    let addon: Addon
    @Environment(Plop.self) private var plop
    @State private var fix = ""
    @State private var isTyping = false
    @State private var isFixing = false

    var body: some View {
        Column(width: Extent.reading, gap: Space.group) {
            head
            if addon.canEdit { talk }
            if addon.canEdit, let asked = addon.asked { AddonPrompt(addon: addon.id, saved: asked) }
            facts
        }
    }

    private var head: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            VStack(alignment: .leading, spacing: 6) {
                Text(addon.name).type(.title).foregroundStyle(Tone.strong).textSelection(.enabled).accessibilityAddTraits(.isHeader)
                if let about = addon.about { Text(about).type(.row).foregroundStyle(Tone.muted) }
            }
            .padding(.top, Space.small)
            Rows {
                SwitchRow(say("켜 두기"), Binding { addon.isOn } set: { plop.set(addon: addon.id, on: $0) }, sub: addon.when)
                if addon.isOn, !addon.isTool, addon.error == nil {
                    Row(say("지금 한 번 하기"), action: { plop.press(addon: addon.id, .run) }) { EmptyView() } tail: {
                        if addon.isBusy { PlopDesign.Mark.running }
                    }
                }
            }
            if let error = addon.error { Hint(error, .report) }
        }
    }

    private var talk: some View {
        VStack(alignment: .leading, spacing: Space.small) {
            SectionHead(say("말로 고치기")).padding(.horizontal, Space.card)
            BookingWords(text: $fix, isTyping: $isTyping, hint: say("아침 8시로 옮기고 날씨도 같이 알려 줘"))
            HStack {
                Spacer(minLength: 0)
                GlassButton(isFixing ? say("고치는 중") : say("고치기"), nil, .main, size: .small, action: send).disabled(said.isEmpty || isFixing)
            }
        }
    }

    private var said: String { fix.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func send() {
        isFixing = true
        Task {
            if await plop.fix(addon: addon.id, said) { fix = "" }
            isFixing = false
        }
    }

    @ViewBuilder private var facts: some View {
        let last = addon.last.map { last in [last.at.map { Moment.ago($0) }, last.text].compactMap(\.self).joined(separator: " · ") }
        if last != nil || addon.use != nil || !addon.rights.isEmpty {
            Card {
                VStack(alignment: .leading, spacing: Space.medium) {
                    FactLine(say("지난번"), last)
                    FactLine(say("부르는 말"), addon.use)
                    FactLine(say("쓰는 권한"), addon.rights.isEmpty ? nil : addon.rights.joined(separator: ", "))
                }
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
            SectionHead(say("시키는 말")).padding(.horizontal, Space.card)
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
