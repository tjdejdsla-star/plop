import PlopData
import PlopDesign
import PlopStore
import SwiftUI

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
        SettingPage(title(shelf.value), lead: shelf.value.map(lead)) {
            VStack(alignment: .leading, spacing: 10) {
                Text(say("한 줄에 하나씩 적어요. ## 뒤의 말은 갈래의 이름이에요. 지운 줄은 잊어요."))
                    .lineSpacing(2).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
                Loaded(shelf) { editor($0) }
            }
            .padding(.top, 12)
        } tail: {
            Button(action: save) {
                Text(isSaving ? say("저장 중") : say("저장")).type(.row, isChanged(shelf.value) ? .semibold : .medium)
                    .foregroundStyle(isChanged(shelf.value) ? Tone.strong : Tone.trace)
                    .padding(.horizontal, 10).frame(minHeight: Extent.touch).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(!isChanged(shelf.value) || isSaving)
        }
    }

    private func title(_ sheet: Sheet?) -> String { sheet.map { $0.isMe ? say("나") : $0.title } ?? (id == "me" ? say("나") : say("기억")) }
    private func lead(_ sheet: Sheet) -> String {
        sheet.updated.map { say("\(Moment.date($0)) \(Moment.clock($0)) 고침") } ?? say("아직 고친 적 없어요")
    }
    private func isChanged(_ sheet: Sheet?) -> Bool { text.map { $0 != (base ?? sheet)?.text } ?? false }

    private func editor(_ sheet: Sheet) -> some View {
        TextField(
            "", text: Binding { text ?? sheet.text ?? "" } set: {
                if base == nil { base = sheet }
                text = $0
            }, axis: .vertical
        )
        .textFieldStyle(.plain)
        .lineSpacing(7).type(.value).foregroundStyle(Tone.strong)
        .lineLimit(14...)
        .autocorrectionDisabled()
        .padding(.horizontal, pick(14, 18)).padding(.vertical, 14)
        .background(Tone.card, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(Tone.line, lineWidth: 1) }
        .accessibilityLabel(say("기억 글"))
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
