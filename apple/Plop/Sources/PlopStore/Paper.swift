import Foundation
import Observation
import PlopData

/// 파일 한 장: 읽은 것, 고치는 중인 글, 다른 데서 먼저 고쳤는지.
@Observable public final class Paper {
    public let path: String
    public let root: String
    public private(set) var page: PlopData.Page?
    public private(set) var fault: Fault?
    /// 고치는 중인 글.
    public var text = ""
    public private(set) var isEditing = false
    public private(set) var isSaving = false
    /// 내가 고치는 사이 다른 데서 먼저 고쳤다. 덮을지 새로 읽을지 사람이 고른다.
    public private(set) var isBehind = false

    @ObservationIgnored private let wire: Wire

    init(_ wire: Wire, _ path: String, in root: String) {
        self.wire = wire
        self.path = path
        self.root = root
    }

    public var name: String { path.split(separator: "/").last.map(String.init) ?? path }
    public var isChanged: Bool { isEditing && text != page?.text }
    /// 그림, 영상, 그 밖의 파일의 몸.
    public var media: Media? { API.body(of: path, in: root) }

    /// 다시 읽는다. 고치는 중이면 건드리지 않는다.
    public func load() async {
        guard !isEditing else { return }
        do throws(Fault) {
            page = try await wire.ask(API.page(path, in: root))
            fault = nil
        } catch {
            if page == nil { fault = error }
        }
    }

    public func edit() {
        guard let page else { return }
        text = page.text
        isBehind = false
        isEditing = true
    }

    /// 고치던 것을 버린다.
    public func drop() {
        isEditing = false
        isBehind = false
        text = ""
    }

    /// 남긴다. `over` 면 다른 데서 고친 것 위에 내 것을 덮는다. 안 되면 까닭을 돌려준다.
    public func save(over: Bool = false) async -> String? {
        guard var page, !isSaving else { return nil }
        isSaving = true
        defer { isSaving = false }
        do throws(Fault) {
            if over { page.tag = try await wire.ask(API.page(path, in: root)).tag }
            page.tag = try await wire.ask(API.write(path, in: root, text, tag: page.tag))
            page.text = text
            self.page = page
            drop()
            return nil
        } catch .refused(status: 409, say: _) {
            isBehind = true
            return nil
        } catch {
            return error.line
        }
    }

    /// 내가 고친 것을 버리고 새로 읽는다.
    public func reread() async {
        drop()
        await load()
    }
}

extension Files {
    /// 파일 한 장을 연다. 고치다 만 것은 화면을 옮겨도 남는다.
    public func paper(_ path: String, in root: String) -> Paper {
        let key = "\(root)\n\(path)"
        papers = papers.filter { $0.key == key || $0.value.isChanged }
        if let known = papers[key] { return known }
        let new = Paper(wire, path, in: root)
        papers[key] = new
        return new
    }
}
