import SwiftUI
import UniformTypeIdentifiers

/// 파일로 내보낼 글 하나.
nonisolated struct TalkFile: FileDocument {
    static let readableContentTypes: [UTType] = [.plainText]
    private let text: String

    init(_ text: String) { self.text = text }
    init(configuration: ReadConfiguration) throws { text = configuration.file.regularFileContents.map { String(decoding: $0, as: UTF8.self) } ?? "" }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: Data(text.utf8)) }
}
