import Foundation

extension API {
    /// 이 기기에서 보고 있는지. `thread` 는 띄워 둔 스레드.
    public static func presence(device: String, app: String, isSeen: Bool, thread: Int?) -> Call {
        post("/presence", ["device": .string(device), "app": .string(app), "visible": .bool(isSeen), "thread": JSON(thread)])
    }

    /// 실시간 현황을 밀어 넣어 달라는 부탁. 그 길이 없는 본체는 안 된다고 답한다.
    public static func live(token: Data, activity: String, isSandbox: Bool) -> Call {
        post(
            "/push/live",
            [
                "token": .string(token.map { String(format: "%02x", $0) }.joined()), "env": .string(isSandbox ? "sandbox" : "production"),
                "activity": .string(activity),
            ])
    }
}

/// 메모로 담은 것의 답.
public struct Stowed: Readable {
    public var isKept: Bool
    /// 본체가 한 말. 담지 못했으면 그 까닭이다.
    public var line: String?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        isKept = json["memo"].text != "fail"
        line = json["say"].line
    }
}

/// 디스크에 둔 채로 보내는 파일. 공유 메뉴는 쓸 수 있는 메모리가 작아서 영상을 통째로 올릴 수 없다.
public struct FileOnDisk: Sendable, Equatable, Codable {
    public var name: String
    /// "video/mp4" 같은 것.
    public var type: String
    public var url: URL

    public init(name: String, type: String, url: URL) {
        self.name = name
        self.type = type
        self.url = url
    }
}

extension API {
    /// 파일이 붙은 말. 보낼 몸을 `desk` 에 흘려 적고, 그 파일을 조금씩 읽으며 보낸다. 보낸 뒤에는 `desk` 를 지운다.
    public static func send(_ line: Line, with files: [FileOnDisk], over desk: URL) throws -> Query<Sent> { try send(line).carrying(files, over: desk) }

    /// 묻거나 시키지 않고 메모로만 담는다. `why` 는 왜 담는지 한 줄, `id` 는 두 번 닿아도 한 번만 담게 하는 표다.
    public static func keep(_ text: String, why: String, id: String, with files: [FileOnDisk], over desk: URL) throws -> Query<Stowed> {
        try Query(post("/capture", ["text": .string(text), "memo": ["why": .string(why)], "rid": .string(id)], patience: 30)).carrying(files, over: desk)
    }
}

extension Query {
    fileprivate func carrying(_ files: [FileOnDisk], over desk: URL) throws -> Query {
        guard !files.isEmpty else { return self }
        var fields = JSON(reading: call.body ?? Data())?.fields ?? [:]
        fields["files"] = nil
        try Data().write(to: desk)
        let pen = try FileHandle(forWritingTo: desk)
        defer { try? pen.close() }
        try pen.write(contentsOf: JSON.object(fields).data.dropLast())
        for (i, file) in files.enumerated() {
            try pen.write(contentsOf: Data(i == 0 ? #","files":["#.utf8 : ",".utf8))
            let head: JSON = ["name": .string(file.name), "type": .string(file.type)]
            try pen.write(contentsOf: head.data.dropLast() + Data(#","data":""#.utf8))
            try Self.pour(file.url, into: pen)
            try pen.write(contentsOf: Data(#""}"#.utf8))
        }
        try pen.write(contentsOf: Data("]}".utf8))
        var next = self
        // 디스크의 파일을 메모리처럼 보기만 한다. 읽은 데까지만 잠깐 올라왔다 내려간다
        next.call.body = try Data(contentsOf: desk, options: .alwaysMapped)
        next.call.patience = 300
        return next
    }

    /// 세 바이트가 네 글자가 되므로, 셋으로 나뉘는 만큼씩 바꾸면 이어 붙여도 하나다.
    private static func pour(_ file: URL, into pen: FileHandle) throws {
        let reader = try FileHandle(forReadingFrom: file)
        defer { try? reader.close() }
        var rest = Data()
        while true {
            let isOver = try autoreleasepool {
                let new = try reader.read(upToCount: 768 << 10) ?? Data()
                rest.append(new)
                let take = new.isEmpty ? rest.count : rest.count / 3 * 3
                try pen.write(contentsOf: rest.prefix(take).base64EncodedData())
                rest = Data(rest.dropFirst(take))
                return new.isEmpty
            }
            if isOver { return }
        }
    }
}
