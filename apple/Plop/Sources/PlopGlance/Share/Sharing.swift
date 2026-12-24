#if os(iOS)
import Foundation
import PlopData
import PlopStore
import UIKit

/// 공유 창의 속: 받은 것, 고른 길, 보내기.
@Observable public final class Sharing {
    enum Stage: Equatable {
        /// 다른 앱이 건네는 것을 받는 중.
        case taking
        case writing
        case sending
        /// 끝났다. 창이 곧 닫힌다.
        case over(String)
    }

    private(set) var stage = Stage.taking
    var kind = Parcel.Kind.line
    var note = ""
    private(set) var given = ""
    private(set) var links: [URL] = []
    private(set) var files: [FileOnDisk] = []
    private(set) var thumbs: [URL: UIImage] = [:]
    /// 담지 못한 것이나 보내지 못한 까닭.
    private(set) var trouble: String?
    /// 이어 둔 컴퓨터가 없다.
    private(set) var isAlone = false

    @ObservationIgnored private let basket = Basket()
    @ObservationIgnored private let root: URL
    @ObservationIgnored private let close: () -> Void

    public init(in root: URL = .plop, close: @escaping () -> Void) { (self.root, self.close) = (root, close) }

    /// 갤러리에서 받은 것처럼 채운다.
    init(given: String, links: [URL], files: [FileOnDisk], kind: Parcel.Kind, note: String = "", trouble: String? = nil) {
        (root, close) = (.temporaryDirectory, {})
        self.note = note
        (self.given, self.links, self.files, self.kind, self.trouble) = (given, links, files, kind, trouble)
        stage = .writing
    }

    public func take(_ items: [NSExtensionItem]) async {
        do throws(Errand.Trouble) { _ = try Errand(in: root) } catch { isAlone = error == .alone }
        await basket.take(items)
        (links, files) = (basket.links, basket.files)
        trouble = basket.left.first
        // 링크는 메모로 담고, 글은 고쳐서 보낼 수 있게 칸에 넣는다
        if !links.isEmpty, files.isEmpty { (kind, given) = (.memo, basket.text.joined(separator: "\n")) } else { note = basket.text.joined(separator: "\n") }
        stage = .writing
        for file in files { thumbs[file.url] = await Basket.thumb(file) }
    }

    var canSend: Bool {
        let hasWords = !(note + given).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        return stage == .writing && !isAlone && (hasWords || !links.isEmpty || !files.isEmpty)
    }

    func drop(_ file: FileOnDisk) { files.removeAll { $0 == file } }

    func cancel() {
        basket.clear()
        close()
    }

    func send() async {
        guard canSend else { return }
        (stage, trouble) = (.sending, nil)
        let text = ([given] + links.map(\.absoluteString)).filter { !$0.isEmpty }.joined(separator: "\n")
        let parcel = Parcel(kind, note: note.trimmingCharacters(in: .whitespacesAndNewlines), text: text, files: files)
        do {
            await finish(try await Delivery.send(parcel, in: root))
        } catch {
            stage = .writing
            trouble = error.line
        }
    }

    private func finish(_ end: Delivery.End) async {
        switch end {
        case .sent: stage = .over(kind == .memo ? say("메모에 담았어요") : say("맡겼어요"))
        case .waiting: stage = .over(say("적어 두었어요. 컴퓨터에 닿으면 보낼게요"))
        }
        try? await Task.sleep(for: .seconds(end == .waiting ? 1.8 : 0.7))
        basket.clear()
        close()
    }
}
#endif
