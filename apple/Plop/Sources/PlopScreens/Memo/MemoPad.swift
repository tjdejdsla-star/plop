import PhotosUI
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 새 메모를 쓰는 칸. 링크도 생각도 여기에 적는다.
struct NewMemo: View {
    /// 아직 없는 메모. 본체의 번호는 1 부터다.
    static let target = Target.memo(0)

    @Environment(Plop.self) private var plop

    var body: some View {
        MemoPad(Self.target, say("링크나 메모를 적어 두세요"), say("담기")) { await plop.add(memo: $0, url: nil, files: $1) != nil }
    }
}

/// 글과 붙인 것을 메모로 보내는 칸. 쓰던 글은 화면을 옮겨도 남는다.
struct MemoPad: View {
    private let target: Target
    private let hint: String
    private let deed: String
    private let put: (String, [Line.Attachment]) async -> Bool
    @Environment(Plop.self) private var plop
    @State private var isSending = false

    init(_ target: Target, _ hint: String, _ deed: String, put: @escaping (String, [Line.Attachment]) async -> Bool) {
        self.target = target
        self.hint = hint
        self.deed = deed
        self.put = put
    }

    var body: some View {
        @Bindable var pen = plop.pens[target]
        Composer {
            MemoAdd(pen: pen)
        } field: {
            VStack(alignment: .leading, spacing: 0) {
                Tray(pen: pen)
                Editor($pen.text, hint, focus: $pen.isTyping, send: send, paste: { Clip(pen: pen, plop: plop).take($0) })
            }
        } tail: {
            GlassButton(.send, deed, .main, action: send).disabled(pen.isEmpty || isSending)
        }
        .takesDrops(pen, plop)
    }

    /// 닿지 않았으면 쓴 것을 그대로 둔다.
    private func send() {
        let pen = plop.pens[target]
        guard !pen.isEmpty, !isSending else { return }
        let (text, files) = (pen.text.trimmingCharacters(in: .whitespacesAndNewlines), pen.files)
        isSending = true
        Task {
            if await put(text, files.map(\.file)) {
                if pen.text.trimmingCharacters(in: .whitespacesAndNewlines) == text { pen.text = "" }
                files.forEach { pen.detach($0.id) }
            }
            isSending = false
        }
    }
}

/// 메모에 붙일 것을 고르는 `+`.
struct MemoAdd: View {
    private enum Picker { case photos, files, camera }

    let pen: Pen
    @Environment(Plop.self) private var plop
    @State private var isOpen = false
    @State private var picker: Picker?
    @State private var photos: [PhotosPickerItem] = []

    var body: some View {
        plus
            .popup($isOpen) { MenuList(items) }
            .photosPicker(
                isPresented: showing(.photos), selection: $photos, maxSelectionCount: max(1, Attach.most - pen.files.count), matching: .any(of: [.images, .videos]))
            .fileImporter(isPresented: showing(.files), allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
                if case .success(let urls) = result { clip.take(urls) }
            }
            .camera(isPresented: showing(.camera)) { clip.take($0, type: .jpeg, name: say("사진") + ".jpg") }
            .onChange(of: photos) {
                guard !photos.isEmpty else { return }
                clip.take(photos)
                photos = []
            }
    }

    @ViewBuilder private var plus: some View {
        #if os(macOS)
        DeskButton(.plus, say("더하기"), chosen: isOpen, size: 12, side: 22) { isOpen.toggle() }
        #else
        GlassButton(.plus, say("더하기"), filled: isOpen) { isOpen.toggle() }
        #endif
    }

    private var clip: Clip { Clip(pen: pen, plop: plop) }

    private var items: [MenuItem] {
        var out = [MenuItem(say("사진"), .photo) { picker = .photos }]
        #if os(iOS)
        out.append(MenuItem(say("사진 찍기"), .camera) { picker = .camera })
        #endif
        out.append(MenuItem(say("파일"), .clip) { picker = .files })
        out.append(MenuItem(say("붙여 넣기"), .copy) { clip.takePasteboard() })
        return out
    }

    private func showing(_ kind: Picker) -> Binding<Bool> { Binding { picker == kind } set: { if !$0, picker == kind { picker = nil } } }
}
