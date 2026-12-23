import Foundation
import Observation
import PlopData

/// 폴더를 나무로 펼친 것. 위에서 아래로 늘어놓은 줄로 들고 있어 화면은 그리기만 한다.
@Observable public final class Tree {
    public struct Row: Identifiable, Equatable {
        /// 뿌리에서 센 자리.
        public var path: String
        public var name: String
        public var depth: Int
        public var isFolder: Bool
        public var isOpen: Bool
        public var isLocked: Bool
        public var id: String { path }
    }

    public let root: String
    public private(set) var rows: [Row] = []
    public private(set) var fault: Fault?
    public private(set) var isLoading = true
    /// 아직 가져오는 중인 폴더.
    public private(set) var waiting: Set<String> = []

    /// 찾는 말. 이름은 바로, 파일 안의 글은 잠깐 뒤에.
    public var word = "" { didSet { if word != oldValue { look() } } }
    public private(set) var names: [String] = []
    public private(set) var spots: [Sighting] = []
    public private(set) var isLooking = false

    @ObservationIgnored private let wire: Wire
    @ObservationIgnored private var folders: [String: Folder] = [:]
    @ObservationIgnored private var open: Set<String> = []
    @ObservationIgnored private var hidden: Set<String> = []
    @ObservationIgnored private var task: Task<Void, Never>?

    init(_ wire: Wire, root: String, open path: String = "") {
        self.wire = wire
        self.root = root
        // 안쪽 폴더로 바로 왔으면 거기까지 펴 둔다
        var way = ""
        for part in path.split(separator: "/") {
            way = way.isEmpty ? String(part) : "\(way)/\(part)"
            open.insert(way)
        }
    }

    /// 펴 둔 것까지 모두 다시 가져온다.
    public func load() async {
        for path in [""] + open.sorted() { await fetch(path) }
        isLoading = false
    }

    public func toggle(_ row: Row) {
        guard row.isFolder, !row.isLocked else { return }
        if open.remove(row.path) == nil {
            open.insert(row.path)
            if folders[row.path] == nil {
                waiting.insert(row.path)
                Task {
                    await fetch(row.path)
                    waiting.remove(row.path)
                }
            }
        }
        draw()
    }

    private func fetch(_ path: String) async {
        do throws(Fault) {
            folders[path] = try await wire.ask(API.folder(path, in: root))
            if path.isEmpty { fault = nil }
        } catch {
            // 그사이 없어진 폴더는 접는다
            if path.isEmpty { if folders[""] == nil { fault = error } } else { open.remove(path) }
        }
        draw()
    }

    private func draw() {
        var new: [Row] = []
        lay("", depth: 0, into: &new)
        if rows != new { rows = new }
    }

    private func lay(_ path: String, depth: Int, into rows: inout [Row]) {
        for entry in folders[path]?.entries ?? [] {
            let place = path.isEmpty ? entry.name : "\(path)/\(entry.name)"
            guard !hidden.contains(place) else { continue }
            let isOpen = entry.isFolder && open.contains(place)
            rows.append(Row(path: place, name: entry.name, depth: depth, isFolder: entry.isFolder, isOpen: isOpen, isLocked: entry.isLocked))
            if isOpen { lay(place, depth: depth + 1, into: &rows) }
        }
    }

    /// 펼친 폴더의 맨 위에 그 파일이 있나.
    public func has(_ name: String) -> Bool { folders[""]?.entries.contains { $0.name == name && !$0.isFolder } ?? false }

    // MARK: 찾기

    private func look() {
        task?.cancel()
        let said = word.trimmingCharacters(in: .whitespacesAndNewlines)
        let sift = Sift(said)
        names = sift.map { sift in rows.filter { !$0.isFolder && sift.finds(Sift.Hay($0.name)) }.map(\.path) } ?? []
        guard !said.isEmpty else {
            spots = []
            isLooking = false
            return
        }
        isLooking = true
        task = Task {
            try? await Task.sleep(for: .milliseconds(200))
            guard !Task.isCancelled else { return }
            let found = try? await wire.ask(API.spots(said, in: root))
            guard !Task.isCancelled else { return }
            let known = Set(names)
            names += (found?.names ?? []).filter { !known.contains($0) }
            spots = found?.lines ?? []
            isLooking = false
        }
    }

    // MARK: 바꾸기

    /// 먼저 목록에서 뺀다. 안 되면 되돌아온다.
    func hide(_ path: String) -> Cover {
        hidden.insert(path)
        draw()
        return { [weak self] keeps in
            guard let self else { return }
            hidden.remove(path)
            draw()
            if keeps { Task { await self.load() } }
        }
    }

    func moved() { Task { await load() } }
}

extension Files {
    public func tree(_ root: String, open path: String = "") -> Tree { Tree(wire, root: root, open: path) }
}

extension Plop {
    public func rename(_ row: Tree.Row, to name: String, in tree: Tree) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name != row.name else { return }
        act(API.rename(file: row.path, in: tree.root, to: name), { keeps in if keeps { tree.moved() } })
    }

    /// 작업 폴더의 정리대기 폴더로 옮긴다. 7초 동안 되돌릴 수 있다.
    public func trash(_ row: Tree.Row, in tree: Tree) {
        later(row.isFolder ? say("\(row.name) 폴더를 지웠어요") : say("\(row.name) 파일을 지웠어요"), API.trash(file: row.path, in: tree.root), tree.hide(row.path))
    }
}
