import Foundation
import PlopData

/// 바뀐 파일들. git 이 준 글이나 본체의 답(/jobs/:n/diff)을 읽어 만든다.
///
///     let patch = await Patch.read(text)
///     let patch = Patch(served: json)
public nonisolated struct Patch: Sendable, Equatable {
    public struct File: Sendable, Equatable, Identifiable {
        public enum Change: Sendable { case changed, added, removed, renamed }
        public enum Kind: Sendable { case text, picture, binary }

        public let id: Int
        public var path: String
        /// 이름이 바뀌었으면 옛 이름
        public var old: String?
        public var change = Change.changed
        public var kind = Kind.text
        public var added = 0
        public var removed = 0
        public var hunks: [Hunk] = []
        /// 어느 묶음(저장소)의 파일인가
        public var site: String?
        /// 이 파일이 어떻게 바뀌었는지 한 줄로 적은 말
        public var say: String?
        /// 기계가 만든 파일이라 접어 둔다
        public var isMade = false
        /// 너무 길어 뒷부분이 오지 않았다
        public var isCut = false

        public var name: String { path.split(separator: "/").last.map(String.init) ?? path }
        public var folder: String { path.split(separator: "/").dropLast().joined(separator: "/") }
        var lines: Int { hunks.reduce(0) { $0 + $1.lines.count } }
    }

    /// 이어지는 줄 한 뭉치.
    public struct Hunk: Sendable, Equatable {
        public var old: Int
        public var new: Int
        /// 이 뭉치가 든 함수나 제목
        public var heading: String?
        public var lines: [Line] = []
    }

    public struct Line: Sendable, Equatable {
        public enum Kind: Sendable { case same, added, removed }
        public var kind: Kind
        public var text: String
        public var old: Int?
        public var new: Int?
        /// 짝이 되는 줄과 다른 낱말(UTF-8 자리)
        public var words: [Range<Int>] = []
    }

    public var files: [File]

    public init(files: [File] = []) { self.files = files }

    public init(_ text: String) {
        var text = text
        files = text.withUTF8 { b in
            var r = PatchReader(b)
            return r.read()
        }
    }

    @concurrent public static func read(_ text: String) async -> Patch { Patch(text) }

    public var added: Int { files.reduce(0) { $0 + $1.added } }
    public var removed: Int { files.reduce(0) { $0 + $1.removed } }
}

nonisolated extension Patch {
    @concurrent public static func read(_ changes: PlopData.Changes) async -> Patch { Patch(served: changes.served) }

    /// 본체의 답. 묶음마다의 patch 와 파일 목록을 합친다. 길어서 잘린 파일도 이름은 보인다.
    public init(served json: JSON) {
        var found: [String: File] = [:], cut = Set<String>()
        for site in json["sites"].list {
            let name = site["name"].text ?? ""
            for file in Patch(site["patch"].text ?? "").files { found["\(name)\n\(file.path)"] = file }
            if site["cut"].bool == true { cut.insert(name) }
        }
        let list = json["files"].list
        guard !list.isEmpty else {
            self.init(files: json["sites"].list.flatMap { Patch($0["patch"].text ?? "").files }.enumerated().map { $1.numbered($0) })
            return
        }
        self.init(files: list.enumerated().compactMap { i, item in
            guard let path = item["path"].text else { return nil }
            let site = item["site"].text ?? "", got = found["\(site)\n\(path)"]
            var file = got?.numbered(i) ?? File(id: i, path: path)
            file.site = item["site"].text
            file.added = item["add"].int ?? file.added
            file.removed = item["del"].int ?? file.removed
            file.say = item["say"].text
            file.isMade = item["gen"].bool == true
            switch item["kind"].text {
            case "image": file.kind = .picture
            case "binary": file.kind = .binary
            default: if item["binary"].bool == true { file.kind = .binary }
            }
            file.isCut = file.kind == .text && cut.contains(site) && file.lines < file.added + file.removed
            return file
        })
    }
}

nonisolated extension Patch.File {
    fileprivate func numbered(_ i: Int) -> Patch.File {
        var f = Patch.File(id: i, path: path)
        (f.old, f.change, f.kind, f.added, f.removed, f.hunks) = (old, change, kind, added, removed, hunks)
        return f
    }

    static func looksLikePicture(_ path: String) -> Bool {
        ["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff", "icns", "ico"].contains(path.split(separator: ".").last?.lowercased() ?? "")
    }
}
