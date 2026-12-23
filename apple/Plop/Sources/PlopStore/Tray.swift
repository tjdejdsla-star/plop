import Foundation
import PlopData

/// 앱 밖에서 맡은 것 하나. 컴퓨터에 닿지 않으면 이대로 적어 두었다가 앱이 보낸다.
public nonisolated struct Parcel: Codable, Sendable, Identifiable, Equatable {
    public enum Kind: String, Codable, Sendable {
        /// 스레드로 맡기는 말.
        case line
        case memo
    }

    /// 두 번 닿아도 본체가 한 번만 받게 하는 표.
    public let id: String
    public var kind: Kind
    /// 내가 적은 한 줄. 메모면 왜 담는지다.
    public var note: String
    /// 다른 앱이 건넨 글과 주소.
    public var text: String
    public var files: [FileOnDisk]
    public var at: Date

    public init(_ kind: Kind, note: String = "", text: String = "", files: [FileOnDisk] = []) {
        (self.kind, self.note, self.text, self.files) = (kind, note, text, files)
        let line = Line("")
        (id, at) = (line.id, line.at)
    }

    /// 맡길 때의 말.
    var line: Line {
        var line = Line([note, text].filter { !$0.isEmpty }.joined(separator: "\n\n"))
        (line.id, line.at) = (id, at)
        return line
    }

    /// 보낸 뒤 본체가 준 답.
    public enum End: Sendable, Equatable {
        case sent(Sent)
        case kept(String?)
    }

    /// 보낸다. 파일은 메모리에 올리지 않는다.
    @discardableResult
    @concurrent public func send(over wire: Wire) async throws -> End {
        let desk = URL.temporaryDirectory.appending(path: "\(id).body")
        defer { try? FileManager.default.removeItem(at: desk) }
        switch kind {
        case .line: return .sent(try await wire.ask(API.send(line, with: files, over: desk)))
        case .memo:
            let got = try await wire.ask(API.keep(text, why: note, id: id, with: files, over: desk))
            guard got.isKept else { throw Fault.refused(status: 409, say: got.line ?? "") }
            return .kept(got.line)
        }
    }
}

/// 이어지지 않을 때 맡은 것을 놓아두는 자리. 하나에 폴더 하나라 앱과 공유 메뉴가 함께 써도 서로 덮어쓰지 않는다.
public nonisolated struct Tray: Sendable {
    private let folder: URL?

    init(in place: URL?) { folder = place?.appending(path: "tray") }

    /// 놓는다. 파일은 여기로 옮긴다.
    public func put(_ parcel: Parcel) throws {
        guard let home = folder?.appending(path: parcel.id) else { return }
        let files = FileManager.default
        try files.createDirectory(at: home, withIntermediateDirectories: true)
        var kept = parcel
        for i in kept.files.indices {
            let to = home.appending(path: "\(i)")
            try files.moveItem(at: kept.files[i].url, to: to)
            kept.files[i].url = to
        }
        // 이것이 있어야 다 놓인 것이다. 맨 나중에 적는다
        try JSONEncoder().encode(kept).write(to: home.appending(path: Self.note), options: Cache.options)
    }

    /// 놓인 것 모두. 먼저 맡은 것부터.
    func all() -> [Parcel] {
        guard let folder, let homes = try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil) else { return [] }
        return homes.compactMap { home in
            guard let data = try? Data(contentsOf: home.appending(path: Self.note)), var parcel = try? JSONDecoder().decode(Parcel.self, from: data)
            else { return nil }
            // 앱을 새로 깔면 폴더의 길이 바뀐다
            for i in parcel.files.indices { parcel.files[i].url = home.appending(path: "\(i)") }
            return parcel
        }.sorted { $0.at < $1.at }
    }

    func remove(_ id: String) {
        if let folder { try? FileManager.default.removeItem(at: folder.appending(path: id)) }
    }

    private static let note = "parcel.json"
}

extension Plop {
    /// 이보다 큰 것은 못 보낸 말의 상자에 담지 않고 디스크에서 바로 보낸다.
    private static let light = 4 << 20

    /// 앱 밖에서 맡았는데 아직 못 보낸 것을 보낸다.
    func collect() {
        for parcel in tray.all() where collecting.insert(parcel.id).inserted {
            if parcel.kind == .line, let line = Self.whole(parcel) {
                send(line)
                tray.remove(parcel.id)
            } else {
                Task { await pass(parcel) }
            }
        }
    }

    private func pass(_ parcel: Parcel) async {
        do {
            try await parcel.send(over: wire)
            tray.remove(parcel.id)
        } catch {
            let fault = Fault(error)
            collecting.remove(parcel.id)
            guard !fault.isPassing else { return }
            // 본체가 안 된다고 한 것은 다시 보내도 같다
            tray.remove(parcel.id)
            tell(fault.line, .fault)
        }
    }

    /// 파일까지 담은 말. 너무 크면 nil.
    private static func whole(_ parcel: Parcel) -> Line? {
        var line = parcel.line
        var left = light
        for file in parcel.files {
            guard let size = try? file.url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size <= left, let data = try? Data(contentsOf: file.url)
            else { return nil }
            left -= size
            line.files.append(Line.Attachment(name: file.name, type: file.type, data: data))
        }
        return line
    }
}
