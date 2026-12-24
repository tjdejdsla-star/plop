import PhotosUI
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 어디서 오든(고르기, 끌어다 놓기, 붙여 넣기, 사진기) 붙일 것을 받아 쓰는 칸에 넣는 손.
struct Clip {
    let pen: Pen
    let plop: Plop

    func take(_ urls: [URL]) {
        add(urls.map { url in { () async throws(Attach.Refusal) in try await Attach.read(url) } })
    }

    func take(_ data: Data, type: UTType, name: String) {
        add([{ () async throws(Attach.Refusal) in try await Attach.picture(data, type: type, named: name) }])
    }

    func take(_ pasted: [Pasted]) {
        add(pasted.map { item in
            { () async throws(Attach.Refusal) in
                switch item {
                case .image(let data, let type): try await Attach.picture(data, type: type, named: Self.name(type))
                case .file(let url): try await Attach.read(url)
                }
            }
        })
    }

    func take(_ photos: [PhotosPickerItem]) {
        add(photos.map { photo in
            { () async throws(Attach.Refusal) in
                if photo.supportedContentTypes.contains(where: { $0.conforms(to: .movie) }) {
                    guard let film = try? await photo.loadTransferable(type: PickedFilm.self) else { throw .unreadable }
                    defer { try? FileManager.default.removeItem(at: film.url) }
                    return try await Attach.read(film.url)
                }
                let type = photo.supportedContentTypes.first ?? .jpeg
                guard let data = try? await photo.loadTransferable(type: Data.self) else { throw .unreadable }
                return try await Attach.picture(data, type: type, named: Self.name(type))
            }
        })
    }

    /// 담은 목소리. 이 기기에서 받아쓴 글을 함께 붙인다.
    func take(voice url: URL, seconds: Int) {
        add([{ () async throws(Attach.Refusal) in
            defer { try? FileManager.default.removeItem(at: url) }
            return try await Attach.voice(url, seconds: seconds, said: await Ears.read(url))
        }])
    }

    private static func name(_ type: UTType) -> String { "\(say("사진")).\(type.preferredFilenameExtension ?? "jpg")" }

    private func add(_ all: [() async throws(Attach.Refusal) -> Attached]) {
        guard !all.isEmpty else { return }
        pen.attach(all)
        if isMac { pen.isTyping = true }
    }

    // MARK: 기기마다 다른 것

    #if os(macOS)
    func takePasteboard() {
        let board = NSPasteboard.general
        if let urls = board.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL], !urls.isEmpty {
            take(urls)
        } else if let data = board.data(forType: .png) {
            take(data, type: .png, name: Self.name(.png))
        } else if let data = board.data(forType: .tiff) {
            take(data, type: .tiff, name: Self.name(.tiff))
        } else if let words = board.string(forType: .string) {
            pen.put(words)
        } else {
            plop.remark(say("붙여 넣을 것이 없어요"))
        }
    }

    /// 스크린숏이 쌓이는 폴더에서 가장 새것.
    func takeLastShot() {
        let set = UserDefaults(suiteName: "com.apple.screencapture")?.string(forKey: "location")
        let folder = set.map { URL(filePath: ($0 as NSString).expandingTildeInPath) } ?? .desktopDirectory
        let files = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.creationDateKey, .contentTypeKey])) ?? []
        let last = files.filter(Self.isShot).max { Self.born($0) < Self.born($1) }
        if let last { take([last]) } else { plop.remark(say("최근 스크린숏이 없어요")) }
    }

    private static func isShot(_ url: URL) -> Bool {
        let type = try? url.resourceValues(forKeys: [.contentTypeKey]).contentType
        return type?.conforms(to: .image) == true && getxattr(url.path, "com.apple.metadata:kMDItemIsScreenCapture", nil, 0, 0, 0) > 0
    }

    private static func born(_ url: URL) -> Date { (try? url.resourceValues(forKeys: [.creationDateKey]).creationDate) ?? .distantPast }
    #else
    func takePasteboard() {
        let board = UIPasteboard.general
        if let image = board.image, let data = image.jpegData(compressionQuality: 0.9) {
            take(data, type: .jpeg, name: Self.name(.jpeg))
        } else if let words = board.string {
            pen.put(words)
        } else {
            plop.remark(say("붙여 넣을 것이 없어요"))
        }
    }
    #endif
}

/// 사진첩의 영상. 메모리에 다 올리지 않고 파일로 받는다.
private struct PickedFilm: Transferable {
    let url: URL

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .movie) { got in
            let mine = URL.temporaryDirectory.appending(path: "\(UUID().uuidString).\(got.file.pathExtension)")
            try FileManager.default.copyItem(at: got.file, to: mine)
            return PickedFilm(url: mine)
        }
    }
}

extension View {
    /// 이 위에 파일을 끌어다 놓으면 쓰는 칸에 붙는다. 대화 화면 전체에도 붙인다.
    func takesDrops(_ pen: Pen?, _ plop: Plop?, isAimed: Binding<Bool>? = nil) -> some View {
        modifier(Drops(pen: pen, plop: plop, isAimed: isAimed))
    }

    /// 사진기. 찍은 것을 JPEG 로 준다. Mac 에는 없다.
    @ViewBuilder func camera(isPresented: Binding<Bool>, taken: @escaping (Data) -> Void) -> some View {
        #if os(iOS)
        fullScreenCover(isPresented: isPresented) { Camera(taken: taken).ignoresSafeArea() }
        #else
        self
        #endif
    }
}

private struct Drops: ViewModifier {
    private static func files(_ items: [NSItemProvider]) async -> [URL] {
        var out: [URL] = []
        for item in items {
            let url = await withCheckedContinuation { done in _ = item.loadObject(ofClass: URL.self) { url, _ in done.resume(returning: url) } }
            if let url, url.isFileURL { out.append(url) }
        }
        return out
    }

    let pen: Pen?
    let plop: Plop?
    /// 놓을 자리임을 스스로 그리는 것은 이것으로 받는다. 없으면 둘레에 선을 두른다.
    let isAimed: Binding<Bool>?
    @State private var isOver = false

    func body(content: Content) -> some View {
        content
            // 끌고 있는 것이 스레드 줄이면 받지 않는다. 주소를 다 받는 `dropDestination` 은 그것도 붙일 것으로 보인다
            .onDrop(of: pen == nil ? [] : [.fileURL], isTargeted: isAimed ?? $isOver) { items in
                guard let pen, let plop else { return false }
                Task { Clip(pen: pen, plop: plop).take(await Self.files(items)) }
                return true
            }
            .overlay {
                if isOver {
                    RoundedRectangle(cornerRadius: Round.large, style: .continuous)
                        .strokeBorder(Tone.strong.opacity(0.5), lineWidth: 1.5)
                        .padding(4)
                        .allowsHitTesting(false)
                }
            }
    }
}

#if os(iOS)
private struct Camera: UIViewControllerRepresentable {
    let taken: (Data) -> Void
    @Environment(\.dismiss) private var dismiss

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let view = UIImagePickerController()
        view.sourceType = UIImagePickerController.isSourceTypeAvailable(.camera) ? .camera : .photoLibrary
        view.delegate = context.coordinator
        return view
    }

    func updateUIViewController(_ view: UIImagePickerController, context: Context) {}
    func makeCoordinator() -> Watcher { Watcher(taken: taken) { dismiss() } }

    final class Watcher: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        private let taken: (Data) -> Void
        private let done: () -> Void

        init(taken: @escaping (Data) -> Void, done: @escaping () -> Void) {
            self.taken = taken
            self.done = done
        }

        func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
            if let image = info[.originalImage] as? UIImage, let data = image.jpegData(compressionQuality: 0.9) { taken(data) }
            done()
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { done() }
    }
}
#endif
