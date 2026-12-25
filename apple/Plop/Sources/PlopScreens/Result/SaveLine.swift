import PlopData
import PlopDesign
import PlopStore
import SwiftUI
import UniformTypeIdentifiers

/// 그림과 파일 아래의 한 줄: 이름과 내려받기. 누르면 어디에 둘지 시스템 창에서 고른다.
struct SaveLine: View {
    let show: Show
    let media: Media
    @State private var isFetching = false
    @State private var isOpen = false
    @State private var file: SavedFile?
    @State private var problem: String?
    @Environment(Plop.self) private var plop
    @Environment(\.thud) private var thud

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button { thud(); Task { await fetch() } } label: { face }
                .buttonStyle(DimStyle())
                .disabled(isFetching)
                .accessibilityLabel(say("\(show.title) 내려받기"))
            if let problem {
                Text(problem).type(.tag, .regular).foregroundStyle(CardInk.soft).fixedSize(horizontal: false, vertical: true)
            }
        }
        .fileExporter(isPresented: $isOpen, document: file, contentType: kind, defaultFilename: show.fileName) { ended in
            if case .failure(let error) = ended, (error as? CocoaError)?.code != .userCancelled {
                problem = say("파일을 저장하지 못했어요. 다시 눌러 주세요.")
            }
            file = nil
        }
    }

    private var face: some View {
        HStack(spacing: 10) {
            Text(show.title).type(.sub, .semibold).foregroundStyle(Tone.strong)
                .multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            HStack(spacing: pick(5, 8)) {
                Glyph(.save, 12)
                Text(isFetching ? say("받는 중") : say("내려받기")).type(.tag, .regular)
            }
            .foregroundStyle(CardInk.soft)
            .fixedSize()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .frame(minHeight: 44)
        .background(Tone.well, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .contentShape(Rectangle())
    }

    private var kind: UTType { show.fileName.split(separator: ".").last.flatMap { UTType(filenameExtension: String($0)) } ?? .data }

    private func fetch() async {
        isFetching = true
        problem = nil
        do throws(Fault) {
            file = SavedFile(data: try await plop.media.data(media))
            isOpen = true
        } catch {
            problem = error.line
        }
        isFetching = false
    }
}

/// 받은 그대로 저장할 파일.
private nonisolated struct SavedFile: FileDocument {
    static let readableContentTypes: [UTType] = [.data]
    let data: Data

    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}
