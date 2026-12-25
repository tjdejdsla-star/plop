#if os(macOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 나를 기억하기: 나와 프로젝트마다 한 장의 글. 다른 곳에서 먼저 바뀌었으면 덮지 않는다.
struct MemoryDesk: View {
    private let first: String?
    @Environment(Plop.self) private var plop
    @State private var picked: String?
    /// 고치던 글이 있는 장. 있는 동안에는 다른 장으로 넘어가지 못한다.
    @State private var edited: String?

    init(_ first: String?) { self.first = first }

    var body: some View {
        let sheets = plop.settings.sheets.value ?? []
        let id = picked ?? first ?? sheets.first?.id
        DeskDoc(say("나를 기억하기")) {
            if sheets.count > 1 {
                Flow(spacing: 6) {
                    ForEach(sheets) { sheet in
                        DeskPill(sheet.isMe ? say("나") : sheet.title, isMain: sheet.id == id) { picked = sheet.id }
                            .disabled(edited != nil && edited != sheet.id)
                            .accessibilityAddTraits(sheet.id == id ? .isSelected : [])
                    }
                }
                .padding(.top, 14)
            }
            if let id { MemorySheet(id: id) { edited = $0 ? id : nil }.id(id) }
        }
        .task { await plop.settings.sheets.watch() }
    }
}

private struct MemorySheet: View {
    let id: String
    let changed: (Bool) -> Void
    @Environment(Plop.self) private var plop
    @State private var text = ""
    /// 고치기 시작한 판. 다른 데서 먼저 고쳤는지는 이것으로 안다.
    @State private var base: Sheet?
    @State private var isLate = false
    @State private var left = 0
    @State private var isSaving = false
    @FocusState private var isTyping: Bool

    var body: some View {
        let shelf = plop.settings.sheet(id)
        VStack(alignment: .leading, spacing: 10) {
            if let base {
                let hint = base.hint ?? say("부르는 이름, 좋아하는 말투처럼 늘 알아 두면 좋은 것")
                TextField(text: $text, prompt: Text(hint).foregroundStyle(Tone.hint), axis: .vertical) { Text(say("기억")) }
                    .textFieldStyle(.plain).lineSpacing(6).lineLimit(8...).autocorrectionDisabled().focused($isTyping)
                foot
            } else {
                HStack(spacing: 12) {
                    Text(shelf.fault == nil ? say("불러오는 중이에요") : say("불러오지 못했어요")).foregroundStyle(Tone.muted)
                    if shelf.fault != nil { DeskPill(say("다시 불러오기")) { shelf.refresh() } }
                }
                .frame(maxWidth: .infinity, minHeight: 60, alignment: .leading)
            }
        }
        .padding(EdgeInsets(top: 14, leading: 16, bottom: 10, trailing: 16))
        .deskField()
        .task { await shelf.watch() }
        // 고치는 동안 온 것은 받지 않는다. 저장할 때 본체가 알려 준다
        .onChange(of: shelf.value, initial: true) { _, new in if let new, new.text != nil, !isChanged { take(new) } }
        .onChange(of: isChanged) { _, on in changed(on) }
    }

    private var foot: some View {
        HStack(spacing: 10) {
            Text(isLate ? say("다른 곳에서 먼저 바뀌었어요") : left > 0 ? say("비밀처럼 보이는 줄 \(left)개는 빼고 저장했어요") : "").type(12).foregroundStyle(Tone.muted)
            Spacer(minLength: 0)
            if isLate {
                DeskPill(say("다시 불러오기"), action: reload)
            } else {
                DeskPill(isSaving ? say("저장 중") : say("저장"), isMain: true, action: save)
                    .disabled(!isChanged || isSaving)
                    .keyboardShortcut(.return, modifiers: .command)
            }
        }
    }

    private var isChanged: Bool { base.map { $0.text ?? "" != text } ?? false }

    private func take(_ sheet: Sheet) { (base, text, isLate) = (sheet, sheet.text ?? "", false) }

    private func reload() {
        Task {
            await plop.settings.sheet(id).reload()
            if let new = plop.settings.sheet(id).value { take(new) }
        }
    }

    private func save() {
        guard let base, isChanged, !isSaving else { return }
        isSaving = true
        Task {
            defer { isSaving = false }
            do throws(Fault) {
                try await plop.revise(sheet: base, text)
                if let new = plop.settings.sheet(id).value {
                    take(new)
                    left = new.skipped
                }
                plop.remark(say("저장했어요"))
            } catch {
                if case .refused(409, _) = error { isLate = true } else { plop.remark(say("지금은 저장하지 못했어요")) }
            }
        }
    }
}
#endif
