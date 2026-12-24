#if os(macOS)
import PlopDesign
import PlopStore
import SwiftUI

/// 파일 하나를 하던 일 위에서 고치는 창. 고치다 만 글은 창을 닫아도 남는다.
public struct PaperWindow: View {
    private let path: String
    private let root: String
    private let close: () -> Void
    @State private var paper: Paper?
    @Environment(Plop.self) private var plop

    public init(_ path: String, in root: String, close: @escaping () -> Void) {
        self.path = path
        self.root = root
        self.close = close
    }

    public var body: some View {
        SheetFrame(path, isBusy: paper?.isSaving == true, isWhole: true, close: close) {
            if let paper { PaperField(paper: paper) }
        } foot: {
            Spacer(minLength: 0)
            DeskPill(say("취소"), isBig: true, action: close)
            DeskPill(say("저장"), isMain: true, isBig: true, action: save)
                .keyboardShortcut("s")
                .disabled(paper?.isChanged != true)
        }
        .task {
            let new = plop.files.paper(path, in: root)
            if !new.isChanged { new.drop() }
            await new.load()
            if !new.isEditing { new.edit() }
            paper = new
        }
        // 남겼거나 새로 읽기로 했다
        .onChange(of: paper?.isEditing) { was, isNow in
            guard was == true, isNow == false else { return }
            plop.files.walk(in: root).reload()
            close()
        }
    }

    private func save() {
        guard let paper else { return }
        Task {
            if let why = await paper.save() { return plop.remark(why) }
            if paper.isEditing { plop.remark(say("저장 실패 · 원본 변경 여부 확인")) } else { plop.tell(say("저장됨")) }
        }
    }
}

private struct PaperField: View {
    @Bindable var paper: Paper

    var body: some View {
        CodeField(text: $paper.text).accessibilityLabel(say("파일 내용")).bottomBar { if paper.isBehind { PaperBehind(paper: paper) } }
    }
}
#endif
