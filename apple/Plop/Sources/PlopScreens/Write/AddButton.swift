import PhotosUI
import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// 쓰는 칸 왼쪽의 `+`. 붙이는 것 몇 가지와, 늘 쓰지 않는 것을 모아 둔 "더 보기".
/// 아이폰은 단추 자리에서 유리 카드가 펴지고 Mac 은 시스템의 메뉴가 열린다.
struct AddButton: View {
    let pen: Pen
    let plop: Plop
    let chat: OpenChat?
    let spot: Nearby.Spot
    let near: Nearby
    /// 하던 일에 바로 끼워 넣을 수 있나.
    let canNow: Bool
    let stop: (() -> Void)?
    let listen: () -> Void
    let record: () -> Void
    /// 폴더 찾는 판을 이 단추 자리에서 편다(아이폰).
    let find: (CGRect) -> Void
    @State private var isOpen = false
    @State private var picker: Picker?
    @State private var page: MoreLines.Page?
    @State private var photos: [PhotosPickerItem] = []
    @State private var frame = CGRect.zero
    @AppStorage(Taste.Key.manner) private var manner = Taste.Manner.detail

    enum Picker { case photos, shots, files, camera }

    var body: some View {
        face
            .panel(at: $page) { page in AddPage(page: page, pen: pen, chat: chat) { self.page = nil } }
            .photosPicker(
                isPresented: showing(pick([.photos, .shots], [.shots])), selection: $photos, maxSelectionCount: max(1, pen.room), selectionBehavior: .ordered,
                matching: picker == .shots ? .screenshots : .any(of: [.images, .videos]))
            .fileImporter(isPresented: showing([.files]), allowedContentTypes: [.data], allowsMultipleSelection: true) { result in
                if case .success(let urls) = result { clip.take(urls) }
            }
            .onChange(of: photos) {
                guard !photos.isEmpty else { return }
                clip.take(photos)
                photos = []
            }
            #if os(iOS)
            .onGeometryChange(for: CGRect.self, of: { $0.frame(in: .global) }) { frame = $0 }
            .camera(isPresented: showing([.camera])) { clip.take($0, type: .jpeg, name: say("사진") + ".jpg") }
            .photoShelf(isPresented: showing([.photos]), most: pen.room, back: { isOpen = true }, picked: clip.take)
            #endif
    }

    private var clip: Clip { Clip(pen: pen, plop: plop) }

    private func showing(_ kinds: [Picker]) -> Binding<Bool> {
        Binding { picker.map(kinds.contains) ?? false } set: { if !$0, picker.map(kinds.contains) ?? false { picker = nil } }
    }

    private func more(_ close: @escaping () -> Void = {}) -> MoreLines {
        MoreLines(pen: pen, plop: plop, chat: chat, starts: near.starts, canNow: canNow, stop: stop, listen: listen, shots: takeShots, open: { page = $0 }, close: close)
    }

    #if os(macOS)
    private var face: some View {
        ComposerMenu(say("사진 또는 파일 첨부")) {
            Button(say("사진 및 동영상…"), systemImage: "photo") { picker = .photos }.disabled(pen.room == 0)
            Button(say("파일 선택…"), systemImage: "paperclip") { picker = .files }.disabled(pen.room == 0)
            if manner == .simple { Button(say("작업 폴더 선택…"), systemImage: "folder") { browseFolder(for: pen, plop, spot) } }
            Menu(say("더 보기"), systemImage: "ellipsis") { more() }
        } face: {
            Glyph(.plus, 16, .medium).foregroundStyle(Tone.muted).frame(width: 32, height: 32)
        }
    }

    private func takeShots() { clip.takeLastShot() }
    #else
    private var face: some View {
        GlassButton(.plus, say("사진·파일 붙이기"), filled: isOpen) {
            // 글자판을 둔 채 펴면 좁은 틈에 카드가 끼인다
            pen.isTyping = false
            isOpen.toggle()
        }
            .keyboardShortcut(pen.isTyping ? KeyboardShortcut("a", modifiers: [.command, .shift]) : nil)
            .popup($isOpen, .over) {
                PlusCard(isFull: pen.room == 0, more: more { isOpen = false }) { choose($0) }
            }
    }

    private func choose(_ act: PlusCard.Act) {
        isOpen = false
        switch act {
        case .camera: picker = .camera
        case .photos: picker = .photos
        case .files: picker = .files
        case .record: record()
        case .folder: find(frame)
        }
    }

    private func takeShots() { picker = .shots }
    #endif
}

#if os(iOS)
/// `+` 에서 펴지는 카드. 그림이 유리 동그라미에 담긴 큰 줄들이다.
private struct PlusCard: View {
    enum Act { case camera, photos, files, record, folder }

    /// 더 붙일 자리가 없나.
    let isFull: Bool
    let more: MoreLines
    let choose: (Act) -> Void
    @ScaledMetric(relativeTo: .body) private var line: CGFloat = 56
    @Environment(\.dynamicTypeSize) private var size

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                if UIImagePickerController.isSourceTypeAvailable(.camera) { row(say("카메라"), .camera, .camera).disabled(isFull) }
                row(say("사진"), .photo, .photos).keyboardShortcut("p", modifiers: [.command, .shift]).disabled(isFull)
                row(say("파일"), .clip, .files).keyboardShortcut("f", modifiers: [.command, .shift]).disabled(isFull)
                if more.pen.target == .home { row(say("녹음"), .mic, .record).disabled(isFull) }
                row(say("Mac 폴더 찾기"), .project, .folder)
                // 메뉴의 이름표 안에 둔 유리는 제자리를 벗어나 그려진다. 줄은 밑에 그대로 그리고 그 위를 누르게 한다
                face(say("더 보기"), .dots).accessibilityHidden(true).overlay {
                    Menu { more } label: { Color.clear.contentShape(Rectangle()) }.menuOrder(.fixed).buttonStyle(.plain).accessibilityLabel(say("더 보기"))
                }
            }
            .padding(10)
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.never)
        // 글자를 크게 하면 이름이 잘리지 않을 만큼 넓힌다
        .frame(maxWidth: size.isAccessibilitySize ? 410 : 286)
    }

    private func row(_ title: String, _ icon: Icon, _ act: Act) -> some View {
        Button { choose(act) } label: { face(title, icon) }
            .buttonStyle(.plain)
            .accessibilityHint(isFull && act != .folder ? say("한 번에 여섯 개까지 붙일 수 있어요") : "")
    }

    private func face(_ title: String, _ icon: Icon) -> some View {
        HStack(spacing: 15) {
            Glyph(icon, 17, .medium).frame(width: 38, height: 38).glass(Circle())
            Text(title).font(.body.weight(.medium)).lineLimit(1).minimumScaleFactor(0.85)
            Spacer(minLength: 0)
        }
        .dynamicTypeSize(...DynamicTypeSize.accessibility3)
        .foregroundStyle(Tone.strong)
        .padding(.horizontal, 12)
        .frame(height: min(82, max(52, line)))
        .contentShape(Rectangle())
    }
}
#endif

// MARK: - 판

/// 적거나 여럿을 고르는 것. 메뉴에 담을 수 없어 판으로 연다.
private struct AddPage: View {
    let page: MoreLines.Page
    let pen: Pen
    let chat: OpenChat?
    let close: () -> Void

    var body: some View {
        switch page {
        case .rivals: RivalPage(rivals: Bindable(pen).rivals, done: close)
        case .issues: IssuePicker(pen: pen, done: close)
        case .goal: if let chat { GoalPage(thread: chat.id, done: close) }
        }
    }
}

private struct GoalPage: View {
    let thread: Int
    let done: () -> Void
    @Environment(Plop.self) private var plop
    @State private var words = ""

    var body: some View {
        Panel(say("끝의 기준")) {
            VStack(alignment: .leading, spacing: Space.small) {
                Hint(say("무엇이 되면 끝난 것인지 적어 두면, 맡은 AI 가 그것을 확인하고 끝내요."))
                Editor($words, say("시험이 모두 통과한다"), lines: 2...5, step: .row)
                    .padding(10)
                    .background(Tone.hover, in: RoundedRectangle(cornerRadius: Round.medium, style: .continuous))
                HStack {
                    Spacer()
                    GlassButton(say("남기기"), nil, .main, size: .small) {
                        plop.set(goal: words, thread: thread)
                        done()
                    }
                }
            }
            .padding(.horizontal, 8)
            .padding(.bottom, 6)
        }
        .task { words = await plop.goal(thread: thread) }
    }
}

private extension View {
    /// 단추에서 여는 작은 판. Mac 은 시스템의 말풍선이다.
    @ViewBuilder func panel<Page: Identifiable & Equatable, Content: View>(at page: Binding<Page?>, @ViewBuilder _ content: @escaping (Page) -> Content) -> some View {
        #if os(macOS)
        popover(item: page, arrowEdge: .top, content: content)
        #else
        popup(Binding { page.wrappedValue != nil } set: { if !$0 { page.wrappedValue = nil } }) { if let now = page.wrappedValue { content(now) } }
        #endif
    }
}
