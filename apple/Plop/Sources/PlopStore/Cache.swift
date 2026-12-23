import Foundation
import PlopData
import Synchronization

/// 마지막으로 본 것. 다음에 켤 때 본체를 기다리지 않고 첫 장면에 보인다.
nonisolated final class Cache: Sendable {
    /// 읽는 법이 달라지면 올린다. 다른 판이 남긴 것은 읽지 않는다.
    private static let mark = Data("plop state 1\n".utf8)

    private let file: URL?
    private let queue = DispatchQueue(label: "plop.cache", qos: .utility)
    private struct Waiting {
        var fields: [String: JSON]?
        var isSet = false
    }
    private let waiting = Mutex(Waiting())

    /// `file` 이 nil 이면 남기지 않는다(시험, 미리 보기).
    init(_ file: URL?) {
        self.file = file
    }

    func load() -> Raw {
        guard let file, let data = try? Data(contentsOf: file, options: .mappedIfSafe), data.starts(with: Self.mark),
            let json = JSON(reading: data.dropFirst(Self.mark.count))
        else { return Raw() }
        return Raw(json.fields)
    }

    /// 소식은 1초에도 여러 번 온다. 5초에 한 번만 마지막 것을 적는다.
    func save(_ fields: [String: JSON]) {
        guard file != nil else { return }
        let isFirst = waiting.withLock { w in
            w.fields = fields
            defer { w.isSet = true }
            return !w.isSet
        }
        if isFirst { queue.asyncAfter(deadline: .now() + 5) { self.write() } }
    }

    /// 앱이 닫힐 때 남은 것을 바로 적는다.
    func flush() {
        queue.sync { write() }
    }

    private func write() {
        let fields = waiting.withLock { w in
            defer { w = Waiting() }
            return w.fields
        }
        guard let fields, let file else { return }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? (Self.mark + JSON.object(fields).data).write(to: file, options: Self.options)
    }

    func erase() {
        waiting.withLock { $0 = Waiting() }
        if let file { try? FileManager.default.removeItem(at: file) }
    }

    /// 폰에서는 잠금을 한 번이라도 푼 뒤에만 읽힌다. 알림 확장이 잠긴 화면에서도 읽어야 해서 더 조이지 않는다.
    static var options: Data.WritingOptions {
        #if os(iOS)
            [.atomic, .completeFileProtectionUntilFirstUserAuthentication]
        #else
            .atomic
        #endif
    }
}

/// 이어지지 않을 때 쓴 말을 디스크에 남겨 두는 상자.
nonisolated struct Box: Sendable {
    let file: URL?

    func load() -> [Line] {
        guard let file, let data = try? Data(contentsOf: file) else { return [] }
        return (try? JSONDecoder().decode([Line].self, from: data)) ?? []
    }

    func save(_ lines: [Line]) {
        guard let file else { return }
        guard !lines.isEmpty else {
            try? FileManager.default.removeItem(at: file)
            return
        }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? JSONEncoder().encode(lines).write(to: file, options: Cache.options)
    }
}
