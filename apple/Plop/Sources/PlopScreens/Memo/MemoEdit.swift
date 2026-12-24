#if os(iOS)
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 메모의 이름과 적은 말을 고치는 장. 글이 바뀌면 plop 이 처음부터 다시 읽어서, 치는 동안에는 보내지 않는다.
struct MemoEdit: View {
    let memo: Memo
    @Environment(Plop.self) private var plop
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var text = ""
    @State private var isSaving = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            head
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    cap(say("제목"))
                    TextField(say("제목"), text: $title).type(.body).padding(12).background(Tone.fill, in: box).padding(.top, 6)
                    cap(memo.url == nil ? say("메모") : say("함께 적은 말")).padding(.top, 18)
                    TextEditor(text: $text).type(.value).scrollContentBackground(.hidden).scrollDisabled(true)
                        .padding(8).frame(minHeight: 140).background(Tone.fill, in: box).padding(.top, 6)
                        .accessibilityLabel(memo.url == nil ? say("메모") : say("함께 적은 말"))
                }
                .foregroundStyle(Tone.strong)
                .padding(.horizontal, Space.side).padding(.bottom, Space.far)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .background(Tone.page)
        .toolbarVisibility(.hidden, for: .navigationBar)
        .onAppear { (title, text) = (memo.title, saved) }
    }

    private let box = RoundedRectangle(cornerRadius: 12, style: .continuous)

    private var head: some View {
        ZStack {
            Text(say("메모 고치기")).type(.value, .semibold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            HStack {
                word(say("취소"), Tone.faint) { dismiss() }
                Spacer()
                word(isSaving ? say("저장 중") : say("저장"), Tone.strong, .semibold, action: save).disabled(isSaving)
            }
        }
        .padding(.horizontal, Space.side).padding(.top, 4)
    }

    private func word(_ words: String, _ tone: Color, _ weight: Font.Weight = .regular, action: @escaping () -> Void) -> some View {
        Button(action: action) { Text(words).type(.value, weight).foregroundStyle(tone).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()) }
            .buttonStyle(DimStyle())
    }

    private func cap(_ words: String) -> some View { Text(words).type(.tag, .semibold).foregroundStyle(Tone.faint) }

    private var saved: String { memo.said ?? memo.note ?? "" }

    /// 닿지 않았으면 쓴 것을 둔 채 머문다. 까닭은 알림이 말한다.
    private func save() {
        let name = title.trimmingCharacters(in: .whitespacesAndNewlines), words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let isNamed = !name.isEmpty && name != memo.title, isWritten = !words.isEmpty && words != saved
        guard isNamed || isWritten else { return dismiss() }
        isSaving = true
        Task {
            if await plop.edit(memo: memo.id, name: isNamed ? name : nil, words: isWritten ? words : nil) { dismiss() }
            isSaving = false
        }
    }
}
#endif
