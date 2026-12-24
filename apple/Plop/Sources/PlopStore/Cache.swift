import Foundation
import PlopData
import Synchronization

/// 마지막으로 본 것. 다음에 켤 때 본체를 기다리지 않고 첫 장면에 보인다.
nonisolated final class Cache: Sendable {
    /// 읽는 법이 달라지면 올린다. 다른 판이 남긴 것은 읽지 않는다.
    private static let mark = Data("plop seen 1\n".utf8)

    private struct Inside {
        var state: [String: JSON] = [:]
        /// 선반마다 본체가 준 그대로의 답.
        var shelves: [String: JSON] = [:]
        var isChanged = false
        var isWaiting = false
    }

    private let file: URL?
    private let queue = DispatchQueue(label: "plop.cache", qos: .utility)
    private let inside: Mutex<Inside>

    /// `file` 이 nil 이면 읽지도 남기지도 않는다(시험, 미리 보기).
    init(_ file: URL?) {
        self.file = file
        guard let file, let data = try? Data(contentsOf: file, options: .mappedIfSafe), data.starts(with: Self.mark),
            let json = JSON(reading: data.dropFirst(Self.mark.count))
        else {
            inside = Mutex(Inside())
            return
        }
        inside = Mutex(Inside(state: json["state"].fields, shelves: json["shelves"].fields))
    }

    var state: [String: JSON] { inside.withLock { $0.state } }
    func shelf(_ path: String) -> JSON? { inside.withLock { $0.shelves[path] } }

    func save(state: [String: JSON]) { save { $0.state = state } }
    func save(shelf path: String, _ json: JSON?) { save { $0.shelves[path] = json } }

    /// 다시 켰을 때 첫 장면에만 쓰는 것이라 1분에 한 번이면 넉넉하다. 소식마다 적으면 디스크만 닳는다.
    private func save(_ edit: (inout Inside) -> Void) {
        guard file != nil else { return }
        let isFirst = inside.withLock { i in
            edit(&i)
            i.isChanged = true
            defer { i.isWaiting = true }
            return !i.isWaiting
        }
        if isFirst { queue.asyncAfter(deadline: .now() + 60) { [weak self] in self?.write() } }
    }

    /// 앱이 닫히거나 뒤로 갈 때 바로 적는다.
    func flush() { queue.sync { write() } }

    private func write() {
        let whole = inside.withLock { i -> JSON? in
            defer { (i.isChanged, i.isWaiting) = (false, false) }
            return i.isChanged ? ["state": .object(i.state), "shelves": .object(i.shelves)] : nil
        }
        guard let whole, let file else { return }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? (Self.mark + whole.data).write(to: file, options: Self.options)
    }

    func erase() {
        inside.withLock { $0 = Inside() }
        queue.sync { if let file { try? FileManager.default.removeItem(at: file) } }
    }

    /// 폰에서는 켜고 잠금을 한 번이라도 푼 뒤에만 읽힌다. 알림 확장이 잠긴 화면에서도 읽어야 해서 더 조이지 않는다.
    static var options: Data.WritingOptions {
        #if os(iOS)
            [.atomic, .completeFileProtectionUntilFirstUserAuthentication]
        #else
            .atomic
        #endif
    }
}

/// 이어지지 않을 때 쓴 말을 디스크에 남겨 두는 상자. 붙인 것은 영상까지 있어 크니, 옆의 폴더에 한 번만 따로 적는다.
nonisolated struct Box: Sendable {
    let file: URL?
    private var store: URL? { file?.deletingPathExtension() }

    func load() -> [Line] {
        guard let file, let store, let data = try? Data(contentsOf: file) else { return [] }
        var lines = (try? JSONDecoder().decode([Line].self, from: data)) ?? []
        for i in lines.indices {
            for n in lines[i].files.indices where lines[i].files[n].data.isEmpty {
                lines[i].files[n].data = (try? Data(contentsOf: store.appending(path: "\(lines[i].id)/\(n)"))) ?? Data()
            }
            lines[i].files.removeAll(where: \.data.isEmpty)
        }
        return lines
    }

    func save(_ lines: [Line]) {
        guard let file, let store else { return }
        for old in (try? FileManager.default.contentsOfDirectory(at: store, includingPropertiesForKeys: nil)) ?? [] {
            if !lines.contains(where: { $0.id == old.lastPathComponent }) { try? FileManager.default.removeItem(at: old) }
        }
        guard !lines.isEmpty else {
            try? FileManager.default.removeItem(at: file)
            return
        }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? JSONEncoder().encode(lines.map { apart($0, in: store) }).write(to: file, options: Cache.options)
    }

    /// 붙인 것을 폴더에 적고, 적힌 것은 비운 한 줄.
    private func apart(_ line: Line, in store: URL) -> Line {
        guard !line.files.isEmpty else { return line }
        var line = line
        let desk = store.appending(path: line.id)
        try? FileManager.default.createDirectory(at: desk, withIntermediateDirectories: true)
        for n in line.files.indices {
            let place = desk.appending(path: "\(n)")
            let isKept = FileManager.default.fileExists(atPath: place.path) || (try? line.files[n].data.write(to: place, options: Cache.options)) != nil
            if isKept { line.files[n].data = Data() }
        }
        return line
    }
}
