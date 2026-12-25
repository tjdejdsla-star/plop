import Foundation

/// 본체가 내주는 그림, 영상, 글의 자리. 어느 기기에서나 연결(Transport)을 거쳐 읽는다.
public struct Media: Sendable, Hashable {
    /// `/` 로 시작하는, 이미 다듬은 주소.
    public let path: String

    /// 본체 안의 자리만 받는다. 바깥 주소는 nil.
    public init?(_ path: String?) {
        guard let path, path.hasPrefix("/"), !path.hasPrefix("//") else { return nil }
        self.path = path
    }
}

/// 보여 줄 결과물 하나.
public struct Show: Readable, Hashable, Identifiable {
    public enum Kind: String, Sendable { case page, image, video, audio, pdf, doc, pair, file }

    public var kind: Kind
    public var name: String?
    public var caption: String?
    public var media: Media?
    public var thumb: Media?
    /// 바꾸기 전과 뒤.
    public var before: Media?
    public var after: Media?
    /// 본체 밖의 웹 주소.
    public var web: URL?

    public var id: String { media?.path ?? after?.path ?? web?.absoluteString ?? thumb?.path ?? name ?? kind.rawValue }

    public init?(_ json: JSON) {
        let url = json["url"].text
        media = Media(url)
        web = url.flatMap(Web.init)?.url
        thumb = Media(json["thumb"].text)
        before = Media(json["before"].text)
        after = Media(json["after"].text)
        guard media != nil || after != nil || web != nil || thumb != nil else { return nil }
        kind = json["kind"].text.flatMap(Kind.init) ?? (after != nil ? .pair : .file)
        name = json["name"].text.map(Made.plain)
        caption = json["caption"].line
    }
}

/// 브라우저로 열어도 되는 주소. 다른 앱을 깨우는 주소는 받지 않는다.
struct Web {
    var url: URL
    init?(_ text: String) {
        // 거의 다 본체 안의 자리다. 주소로 뜯어보기 전에 거른다
        guard text.utf8.prefix(4).map({ $0 | 0x20 }) == Array("http".utf8) else { return nil }
        guard let url = URL(string: text), let scheme = url.scheme?.lowercased(), ["http", "https"].contains(scheme), url.host != nil else {
            return nil
        }
        self.url = url
    }
}

/// 결과 글의 뼈대: 한 일 한 문장, 바뀐 것, 못 한 것.
public struct Report: Readable {
    public struct Pair: Sendable, Hashable {
        public var before: String?
        public var after: String
    }

    /// 다른 AI 가 견줘 본 말.
    public struct Verdict: Sendable, Hashable {
        public enum Kind: String, Sendable { case better, trade, risk }
        public var kind: Kind
        public var label: String
        public var text: String?
    }

    public var head: String?
    public var changes: [Pair]
    public var missed: String?
    public var evidence: [String]
    public var evidenceCount: Int
    /// AI 가 쓴 글 그대로(마크다운).
    public var said: String?
    public var more: [String]
    public var verdict: Verdict?
    public var review: Review?

    public init?(_ json: JSON) {
        guard case .object = json else { return nil }
        head = json["head"].line
        changes = Self.pairs(json["changes"])
        missed = json["missed"].line
        evidence = json["evidence"].list.compactMap { $0.line ?? $0["text"].line }
        evidenceCount = max(json["evidence_n"].int ?? 0, evidence.count)
        said = json["said"].text
        more = json["more"].list.compactMap { $0.line ?? $0["text"].line }
        review = json["checked"].one()
        let judge = json["judge"]
        verdict = judge["label"].line.map {
            Verdict(kind: judge["kind"].text.flatMap(Verdict.Kind.init) ?? .trade, label: $0, text: judge["text"].line)
        }
    }

    static func pairs(_ json: JSON) -> [Pair] {
        json.list.compactMap { item in
            (item["after"].line ?? item.line).map { Pair(before: item["before"].line, after: $0) }
        }
    }
}

/// 결과에서 이어서 할 일. 단추 하나.
public struct Next: Readable, Hashable, Identifiable {
    public enum Act: Sendable, Hashable {
        /// 멈춘 데서 다시.
        case again
        /// 처음부터 다시. 누가 할지도 본체가 다시 고른다.
        case afresh
        /// 이 말로 이어서 시키기.
        case follow(String)
        /// 확인할 것 보기.
        case check(Int?)
        case open(Media?)
        case web(URL)
        case share
        /// 쓰는 칸을 열기.
        case write
        /// 다른 AI 로 다시.
        case other
        case cancel
        /// AI 가 보낸 말에 답하기.
        case reply(message: Int, option: Int)
        case call(Call)
    }

    public let id: String
    public var label: String
    public var act: Act
    public var isMain: Bool
    /// 하기 전에 물을 말. 버리기와 되돌리기, 밖으로 내보내는 것에 있다.
    public var asks: String?
    /// 카드 아래에 늘 보이는 것. 아니면 더 보기 안에.
    public var isUpFront: Bool

    public init?(_ json: JSON) {
        guard let label = json["label"].line, let act = Self.act(json) else { return nil }
        self.label = label
        self.act = act
        id = json["id"].text ?? label
        isMain = json["primary"].on
        asks = json["ask"].line
        isUpFront = json["place"].text != "row"
    }

    private static func act(_ json: JSON) -> Act? {
        let url = json["url"].text
        switch json["do"].text {
        case "retry": return .again
        case "rerun": return .afresh
        case "follow": return json["text"].text.map(Act.follow)
        case "mine": return .check(json["mine"].tail)
        case "open": return .open(Media(url))
        case "link": return url.flatMap(Web.init).map { .web($0.url) }
        case "share": return .share
        case "write": return .write
        case "redo": return .other
        case "cancel": return .cancel
        case "reply": return json["msg"].tail.map { .reply(message: $0, option: json["option"].int ?? 0) }
        case "post": return url.flatMap { API.given(path: $0, body: json["body"]) }.map(Act.call)
        default: return nil
        }
    }
}

/// 만든 파일 하나.
public struct Made: Readable, Hashable, Identifiable {
    public var name: String
    public var kind: Show.Kind
    public var media: Media?
    public var id: String { media?.path ?? name }

    public init?(_ json: JSON) {
        guard let name = json["name"].text ?? json["path"].text?.split(separator: "/").last.map(String.init) else { return nil }
        self.name = Self.plain(name)
        // 어떤 본체는 갈래를 "웹 문서" 같은 말로 준다. 그때는 이름의 끝을 본다
        kind = json["kind"].text.flatMap(Show.Kind.init) ?? Show.Kind(name: name)
        media = Media(json["play_url"].text ?? json["url"].text)
    }

    /// 본체는 파일을 모을 때 겹치지 않게 이름 앞에 일 번호를 붙인다("플롭-22-소식지.html"). 사람에게는 쓸모없는 말이라 뗀다.
    static func plain(_ name: String) -> String {
        guard let mark = name.prefixMatch(of: /(?:플롭|plop)-\d+-(?=[^.])/) else { return name }
        return String(name[mark.range.upperBound...])
    }
}

public extension Show.Kind {
    /// 파일 이름의 끝으로 안 갈래.
    init(name: String) {
        self =
            switch name.split(separator: ".").last?.lowercased() ?? "" {
            case "html", "htm": .page
            case "png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "avif", "svg": .image
            case "mp4", "mov", "m4v", "webm": .video
            case "mp3", "m4a", "wav", "aac", "aiff", "aif", "caf", "flac", "ogg", "oga", "opus": .audio
            case "pdf": .pdf
            case "md", "txt", "markdown", "csv", "tsv", "json", "log", "py", "js", "ts", "css", "swift", "sh", "yml", "yaml", "xml": .doc
            default: .file
            }
    }
}

/// 끝난 일 하나. 만든 것과 결과 카드가 이것을 그린다.
public struct Outcome: Readable, Identifiable {
    /// 시안 고르기.
    public struct Drafts: Sendable, Equatable {
        public struct Item: Sendable, Equatable, Identifiable {
            public let id: String
            public var name: String
            public var about: String?
            public var thumb: Media?
            public var media: Media?
            /// 그 파일의 이름. 끝을 보고 무엇인지 안다.
            public var file: String?
        }
        public var items: [Item]
        public var picked: String?
        public var isOpen: Bool
        /// 몇 번째로 만든 것인지.
        public var round = 1
        /// 모두 새로 만드는 중.
        public var isRemade = false
    }

    /// 고른 시안으로 마무리한 결과면 그 시안.
    public struct Chosen: Sendable, Equatable {
        public var id: String
        public var name: String?
    }

    /// 코드가 얼마나 바뀌었나(전문가 화면).
    public struct Size: Sendable, Equatable {
        public var files: Int
        public var added: Int
        public var removed: Int
        public var warning: String?
    }

    /// 이미 끝난 이야기라 단추를 더 보이지 않는다.
    public struct Closed: Sendable, Equatable {
        public var text: String
        public var isNewer: Bool
    }

    /// 끝난 차례마다 하나. 같은 일을 이어 하면 다시 생긴다.
    public let id: Int
    public var job: Int?
    public var title: String
    public var project: String?
    /// 본체가 나눈 갈래의 이름("작업실").
    public var cat: String?
    public var at: Date?
    public var summary: String?
    public var explain: String?
    public var report: Report?
    public var shows: [Show]
    public var file: Made?
    public var thumb: Media?
    public var next: [Next]
    public var pick: Pick?
    public var rate: Int
    public var isFresh: Bool
    public var isPlan: Bool
    public var drafts: Drafts?
    public var chosen: Chosen?
    public var size: Size?
    public var closed: Closed?
    public var used: String?
    /// 걸린 시간(초).
    public var took: Int?

    public init?(_ json: JSON) {
        guard let id = json["done_id"].int ?? json["id"].int else { return nil }
        self.id = id
        job = json["id"].int
        title = json["title"].line ?? say("이름 없는 일")
        project = json["topic"].text
        cat = json["cat"].line
        at = json["notif_stamp"].date ?? Date(day: json["day"].text, time: json["at"].text)
        summary = json["summary"].line
        explain = json["explain"].text
        report = json["report"].one()
        shows = json["show"].all()
        file = json["file"].one()
        thumb = Media(json["thumb"].text)
        next = json["next"].all()
        pick = json["pick"].one()
        rate = json["rate"].int ?? 0
        isFresh = json["fresh"].on
        isPlan = json["plan"].on
        drafts = Self.drafts(json["drafts"])
        chosen = json["from_drafts"]["key"].text.map { Chosen(id: $0, name: json["from_drafts"]["name"].line) }
        size = Self.size(json["x"])
        closed = json["closed"]["text"].line.map { Closed(text: $0, isNewer: json["closed"]["why"].text == "newer") }
        used = json["used"]["text"].text ?? json["used"].text
        took = json["took"].int
        if closed != nil { next = [] }
    }

    /// 무엇을 했는지 한 줄.
    public var line: String { report?.head ?? summary ?? title }

    private static func drafts(_ json: JSON) -> Drafts? {
        let items = json["items"].list.compactMap { item -> Drafts.Item? in
            guard let key = item["key"].text else { return nil }
            return .init(
                id: key, name: item["name"].line ?? key, about: item["desc"].line, thumb: Media(item["thumb"].text),
                media: Media(item["file"]["url"].text), file: item["file"]["name"].text)
        }
        guard !items.isEmpty else { return nil }
        let state = json["state"].text
        return Drafts(items: items, picked: json["picked"].text, isOpen: state == "open", round: json["round"].int ?? 1, isRemade: state == "again")
    }

    private static func size(_ json: JSON) -> Size? {
        guard let files = json["files"].int, files > 0 else { return nil }
        return Size(files: files, added: json["add"].int ?? 0, removed: json["del"].int ?? 0, warning: json["warn"].line)
    }
}

/// 요즘 결과보다 앞의 것 한 묶음. 새것부터 온다.
public struct OlderOutcomes: Readable {
    public var list: [Outcome]
    /// 앞에 더 있다.
    public var hasMore: Bool

    public init?(_ json: JSON) {
        guard case .array = json["done"] else { return nil }
        list = json["done"].all()
        hasMore = json["more"].bool ?? false
    }
}

extension API {
    /// 이 결과보다 앞의 결과 서른 개.
    public static func outcomes(before id: Int) -> Query<OlderOutcomes> { Query(get("/done", ["before": "\(id)"])) }
}
