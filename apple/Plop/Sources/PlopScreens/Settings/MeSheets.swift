import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 기억을 한 장의 글로 고치는 자리들: 나, 그리고 프로젝트마다.
struct SheetPart: View {
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go

    var body: some View {
        SettingLoaded(plop.settings.sheets) { sheets in
            SettingGroup {
                ForEach(sheets.filter(\.isMe)) { row($0, title: say("나에 대한 기억"), .person) }
            }
            let projects = sheets.filter { !$0.isMe }
            if !projects.isEmpty {
                SettingGroup(say("프로젝트마다"), hint: say("그 프로젝트의 일을 할 때만 AI 에게 알려요.")) {
                    ForEach(projects) { row($0, title: $0.title, .folder) }
                }
            }
        }
    }

    private func row(_ sheet: Sheet, title: String, _ icon: Icon) -> some View {
        Row(
            title, icon, sub: sheet.updated.map { say("\(Moment.ago($0)) 고침") }, note: sheet.count > 0 ? say("\(sheet.count)가지") : nil, opens: true,
            action: { go(.settings(.me, at: "sheet.\(sheet.id)")) })
    }
}

/// 기억 한 장. 글을 고치고 남긴다.
struct SheetPage: View {
    let id: String
    @Environment(Plop.self) private var plop
    @State private var text: String?
    @State private var isSaving = false
    /// 고치기 시작한 판. 다른 데서 먼저 고쳤는지는 이것으로 안다.
    @State private var base: Sheet?

    var body: some View {
        let shelf = plop.settings.sheet(id)
        Leaf(title(shelf.value)) {
            Loaded(shelf) { sheet in editor(sheet) }
        } tail: {
            if isChanged(shelf.value) { BarButton(.check, say("저장"), action: save).disabled(isSaving) }
        }
    }

    private func title(_ sheet: Sheet?) -> String { sheet.map { $0.isMe ? say("나에 대한 기억") : $0.title } ?? "" }
    private func isChanged(_ sheet: Sheet?) -> Bool { text.map { $0 != (base ?? sheet)?.text } ?? false }

    private func editor(_ sheet: Sheet) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.medium) {
                Hint(say("한 줄에 하나씩 적어요. ## 뒤의 말은 갈래의 이름이에요. 지운 줄은 잊어요.")).padding(.horizontal, Space.card)
                Card {
                    Editor(
                        Binding { text ?? sheet.text ?? "" } set: {
                            if base == nil { base = sheet }
                            text = $0
                        }, say("여기에 적어요"), lines: 12...200)
                }
            }
            .frame(maxWidth: Extent.reading)
            .padding(.horizontal, Space.side)
            .padding(.vertical, Space.medium)
            .frame(maxWidth: .infinity)
        }
        .livelyScroll()
    }

    private func save() {
        guard let text, let base = base ?? plop.settings.sheet(id).value else { return }
        isSaving = true
        Task {
            if let new = await plop.write(sheet: base, text) {
                plop.settings.sheet(id).refresh()
                (self.text, self.base) = (nil, new)
            }
            isSaving = false
        }
    }
}
