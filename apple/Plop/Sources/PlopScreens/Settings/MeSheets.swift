import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 기억 한 장. 글을 고치고 남긴다. 남기지 않고 나가면 버린다.
struct SheetPage: View {
    let id: String
    @Environment(Plop.self) private var plop
    @State private var text: String?
    @State private var isSaving = false
    /// 고치기 시작한 판. 다른 데서 먼저 고쳤는지는 이것으로 안다.
    @State private var base: Sheet?
    @State private var isOlder = false
    @State private var skipped = 0

    var body: some View {
        let shelf = plop.settings.sheet(id)
        SettingPage(title(shelf.value), lead: shelf.value.map(lead)) {
            VStack(alignment: .leading, spacing: 10) {
                if let hint = shelf.value?.hint { note(hint) }
                if skipped > 0 { note(say("비밀처럼 보이는 줄 \(skipped)개는 빼고 저장했어요")).transition(.opacity) }
                if isOlder { older.transition(.opacity) }
                Loaded(shelf) { editor($0) }
            }
            .padding(.top, 12)
            .animation(Move.small, value: isOlder)
            .animation(Move.small, value: skipped)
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

    private func note(_ words: String) -> some View {
        Text(words).lineSpacing(2).type(.sub).foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true)
    }

    private var older: some View {
        HStack(spacing: Space.medium) {
            Text(say("다른 곳에서 먼저 바뀌었어요")).type(.value, .medium).foregroundStyle(Tone.muted)
            Spacer(minLength: 4)
            Button {
                (text, base, isOlder) = (nil, nil, false)
                plop.settings.sheet(id).refresh()
            } label: {
                Text(say("다시 불러오기")).type(.value, .semibold).foregroundStyle(Tone.strong)
                    .frame(minHeight: Extent.touch).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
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
            defer { isSaving = false }
            do throws(Fault) {
                skipped = try await plop.revise(sheet: base, text).skipped
                (self.text, self.base, isOlder) = (nil, nil, false)
            } catch {
                if case .refused(409, _) = error { isOlder = true } else { plop.tell(error == .away ? error.line : say("지금은 저장하지 못했어요"), .fault) }
            }
        }
    }
}
