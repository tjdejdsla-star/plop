import Foundation
import Observation
import PlopData

/// 작업 폴더를 한 층씩 걷는 것. Mac 의 살펴보기 칸이 쓴다. 다른 갈래를 보고 와도 보던 데에 머문다.
///
///     let walk = plop.files.walk(in: "thread:12")
///     walk.open("src")                                  폴더로 들어간다
///     walk.open("src/a.swift", isFolder: false, line: 7) 파일을 그 줄부터 읽는다
@Observable public final class FileWalk {
    public enum Place: Sendable, Equatable {
        case folder(Folder)
        case page(PlopData.Page)
    }

    public let root: String
    /// 보고 있는 자리. 뿌리면 빈 글.
    public private(set) var path = ""
    public private(set) var place: Place?
    /// 찾아서 온 줄. 그냥 열었으면 0.
    public private(set) var line = 0
    public private(set) var isLoading = false
    /// 마지막으로 가려던 데를 읽지 못했다.
    public private(set) var isLost = false

    public private(set) var isSearching = false
    public var word = ""
    /// 찾은 것. 아직 찾지 않았으면 nil.
    public private(set) var found: Sightings?

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private var task: Task<Void, Never>?

    init(_ wire: Wire, in root: String) {
        self.wire = wire
        self.root = root
    }

    /// 읽고 있는 파일. 폴더를 보고 있으면 nil.
    public var page: PlopData.Page? { if case .page(let page) = place { page } else { nil } }

    /// 처음이면 뿌리를, 읽지 못했으면 보던 데를 다시 연다.
    public func start() { if place == nil, !isLoading { reload() } }
    public func reload() { open(path, isFolder: page == nil) }
    public func up() { open(path.split(separator: "/").dropLast().joined(separator: "/")) }

    public func open(_ path: String = "", isFolder: Bool = true, line: Int = 0) {
        (isSearching, word, found) = (false, "", nil)
        run { [wire, root] in
            let new: Place? =
                isFolder
                ? (try? await wire.ask(API.folder(path, in: root))).map(Place.folder)
                : (try? await wire.ask(API.page(path, in: root))).map(Place.page)
            guard let new, !Task.isCancelled else { return false }
            (self.path, self.line, self.place) = (path, line, new)
            return true
        }
    }

    /// 찾는 칸을 편다. 이미 펴 있으면 보던 데로 돌아간다.
    public func search() { if isSearching { reload() } else { isSearching = true } }

    /// 작업 폴더 전체에서 파일 안의 글을 찾는다.
    public func look() {
        let said = word.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !said.isEmpty else { return }
        run { [wire, root] in
            let new = try? await wire.ask(API.spots(said, in: root, most: 120))
            guard !Task.isCancelled else { return false }
            self.found = new
            return new != nil
        }
    }

    /// 뒤에 가려던 데가 앞의 것을 이긴다.
    private func run(_ work: @escaping () async -> Bool) {
        task?.cancel()
        (isLoading, isLost) = (true, false)
        task = Task {
            let isDone = await work()
            guard !Task.isCancelled else { return }
            (isLoading, isLost) = (false, !isDone)
        }
    }
}

extension Files {
    public func walk(in root: String) -> FileWalk {
        if let known = walks[root] { return known }
        let new = FileWalk(wire, in: root)
        walks[root] = new
        return new
    }
}
