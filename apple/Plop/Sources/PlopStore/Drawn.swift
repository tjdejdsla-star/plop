import CryptoKit
import Foundation

/// 앱이 스스로 떠 둔 첫 모습(웹 화면, PDF, 영상, svg)을 기기에 남겨 둔 곳.
/// 뜨는 데 몇 초씩 걸려서, 다시 열 때마다 새로 뜨면 그동안 자리가 비어 보인다.
public nonisolated struct Drawn: Sendable {
    /// 이만큼 지났으면 남겨 둔 것을 먼저 보이고, 보이지 않는 곳에서 새로 뜬다.
    private static let fresh: TimeInterval = 3600
    private static let most = 160

    private let folder: URL?

    /// `folder` 가 nil 이면 남기지 않는다.
    init(_ folder: URL?) { self.folder = folder }

    /// 남겨 둔 것과, 새로 떠야 하는지.
    @concurrent public func find(_ key: String) async -> (data: Data, isOld: Bool)? {
        guard let file = file(key), let data = try? Data(contentsOf: file), !data.isEmpty else { return nil }
        let made = (try? file.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast
        return (data, made.timeIntervalSinceNow < -Self.fresh)
    }

    @concurrent public func keep(_ data: Data, for key: String) async {
        guard let folder, let file = file(key) else { return }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? data.write(to: file, options: Cache.options)
        trim(folder)
    }

    func erase() {
        if let folder { try? FileManager.default.removeItem(at: folder) }
    }

    /// 오래된 것부터 치운다. 없어도 다시 뜨면 된다.
    private func trim(_ folder: URL) {
        let key = URLResourceKey.contentModificationDateKey
        guard let files = try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [key]), files.count > Self.most else { return }
        let dated = files.map { ($0, (try? $0.resourceValues(forKeys: [key]))?.contentModificationDate ?? .distantPast) }
        for (file, _) in dated.sorted(by: { $0.1 < $1.1 }).prefix(files.count - Self.most * 3 / 4) {
            try? FileManager.default.removeItem(at: file)
        }
    }

    /// 주소에 파일 이름이 들어 있을 수 있어 뜻을 알 수 없는 이름으로 적는다.
    private func file(_ key: String) -> URL? {
        folder?.appending(path: SHA256.hash(data: Data(key.utf8)).prefix(16).map { String(format: "%02x", $0) }.joined())
    }
}
