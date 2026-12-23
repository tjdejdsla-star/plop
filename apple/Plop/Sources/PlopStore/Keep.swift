import Foundation
import PlopData
import Synchronization

/// 마지막에 본 스레드들. 본체에 닿지 않을 때도 지난 대화를 읽을 수 있게 스레드마다 파일 하나로 남긴다.
/// 한 파일에 모으면 하나가 달라질 때마다 전부 다시 적어야 한다.
nonisolated final class Keep: Sendable {
    /// 하나가 크면 몇백 KB 라 요즘 본 것만 둔다.
    private let most: Int
    private let folder: URL?
    private let queue = DispatchQueue(label: "plop.keep", qos: .utility)
    /// 아직 적지 않은 것. nil 은 지울 것.
    private let waiting = Mutex<[Int: JSON?]>([:])

    /// `folder` 가 nil 이면 읽지도 남기지도 않는다.
    init(_ folder: URL?, most: Int = 40) {
        self.folder = folder
        self.most = most
    }

    /// 남겨 둔 것이 없거나 읽히지 않으면 nil.
    @concurrent func recall<Value: Sendable>(_ id: Int, _ read: @Sendable (JSON) -> Value?) async -> Value? {
        if let new = waiting.withLock({ $0[id] }) { return new.flatMap(read) }
        guard let file = file(id), let data = try? Data(contentsOf: file) else { return nil }
        return JSON(reading: data).flatMap(read)
    }

    /// 답이 쓰이는 동안에는 잇따라 온다. 조금 모았다가 마지막 것만 적는다. nil 을 주면 지운다.
    func save(_ id: Int, _ json: JSON?) {
        guard folder != nil else { return }
        let isFirst = waiting.withLock { waiting in
            defer { waiting.updateValue(json, forKey: id) }
            return waiting.isEmpty
        }
        if isFirst { queue.asyncAfter(deadline: .now() + 5) { [weak self] in self?.write() } }
    }

    /// 앱이 닫히거나 뒤로 갈 때 바로 적는다.
    func flush() { queue.sync { write() } }

    func erase() {
        waiting.withLock { $0 = [:] }
        queue.sync { if let folder { try? FileManager.default.removeItem(at: folder) } }
    }

    private func file(_ id: Int) -> URL? { folder?.appending(path: "\(id).json") }

    private func write() {
        let new = waiting.withLock { waiting in
            defer { waiting = [:] }
            return waiting
        }
        guard let folder, !new.isEmpty else { return }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for (id, json) in new {
            guard let file = file(id) else { continue }
            if let json {
                try? json.data.write(to: file, options: Cache.options)
            } else {
                try? FileManager.default.removeItem(at: file)
            }
        }
        trim(folder)
    }

    /// 본 지 오래된 것부터 지운다.
    private func trim(_ folder: URL) {
        let key = URLResourceKey.contentModificationDateKey
        guard let files = try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [key]), files.count > most else { return }
        let dated = files.map { ($0, (try? $0.resourceValues(forKeys: [key]).contentModificationDate) ?? .distantPast) }
        for (file, _) in dated.sorted(by: { $0.1 > $1.1 }).dropFirst(most) { try? FileManager.default.removeItem(at: file) }
    }
}
