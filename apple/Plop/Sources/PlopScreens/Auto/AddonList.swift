import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 내가 붙인 기능들과, 말로 새 기능을 부탁하는 칸.
struct AddonList: View {
    @Environment(Plop.self) private var plop
    @Environment(\.here) private var here
    @Environment(\.go) private var go

    var body: some View {
        Column(width: Extent.reading, gap: Space.group) {
            AddonAsk()
            Loaded(plop.auto.addons) { all in
                let mine = all.filter { !$0.isBuiltIn }
                if mine.isEmpty {
                    Hint(say("붙인 기능은 여기에 모여요"), .spark).padding(.horizontal, Space.card)
                } else {
                    Rows(icons: true) { ForEach(mine) { row($0) } }
                }
            } wait: {
                Rows { SkeletonRows(4) }
            }
        }
    }

    private func row(_ addon: Addon) -> some View {
        KnobRow(addon.name, sub: addon.line, chosen: here == .addon(addon.id), Binding { addon.isOn } set: { plop.set(addon: addon.id, on: $0) }) {
            go(.addon(addon.id))
        } lead: {
            if addon.isBusy { PlopDesign.Mark.running } else { RowIcon(addon.error == nil ? .spark : .report) }
        }
        .heldMenu {
            [
                [
                    addon.canRun ? MenuItem(say("지금 한 번 하기"), .retry) { plop.press(addon: addon.id, .run) } : nil,
                    MenuItem(say("고치기"), .rename) { go(.addon(addon.id)) },
                    addon.canRemove ? MenuItem(say("지우기"), .trash) { plop.press(addon: addon.id, .delete) } : nil,
                ].compactMap(\.self),
            ]
        }
    }
}

extension Addon {
    /// 지금 눌러서 할 수 있나. 도구는 부를 때만 일한다.
    var canRun: Bool { isOn && !isTool && error == nil && !isBusy }

    /// 목록의 둘째 줄. 멈춘 까닭은 열어서 본다.
    var line: String? { error == nil ? when ?? about : say("멈춰 있어요") }
}

/// "…하는 기능 만들어 줘" 를 적는 칸.
private struct AddonAsk: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var text = ""
    @State private var isTyping = false
    @State private var isAsking = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.medium) {
            BookingWords(text: $text, isTyping: $isTyping, hint: say("매일 저녁 내일 준비물을 정리하는 기능 만들어 줘"))
            HStack(alignment: .firstTextBaseline) {
                Hint(say("먼저 계획을 보여 주고, 좋다고 하면 붙여요"))
                Spacer(minLength: Space.small)
                GlassButton(isAsking ? say("보내는 중") : say("계획 보기"), nil, .main, size: .small, action: ask).disabled(said.isEmpty || isAsking)
            }
            .padding(.leading, Space.card)
        }
    }

    private var said: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func ask() {
        isAsking = true
        Task {
            if let plan = await plop.plan(addon: said) {
                text = ""
                go(.plan(plan.id))
            }
            isAsking = false
        }
    }
}
