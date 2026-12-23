/// 글 한 덩이. 목록과 인용을 겹겹이 두지 않고 깊이만 적어 한 줄로 늘어놓는다. 그래야 긴 글에서 보이는 것만 그릴 수 있다.
public nonisolated struct Block: Sendable, Hashable, Identifiable {
    /// 글 안에서의 차례. 뒤에 글이 더 붙어도 앞의 번호는 바뀌지 않는다.
    public let id: Int
    public var body: Body
    /// 목록 안으로 들어간 깊이. 0 은 목록 밖이고, 항목이 아닌데 1 이상이면 앞 항목에 딸린 덩이다.
    public var depth: Int
    /// 인용 표시의 수.
    public var quote: Int
    /// 접힌 머리 아래에 있으면 그 머리의 번호.
    public var under: Int?
    /// 너무 긴 문단을 나눈 뒷부분. 앞 덩이와 사이를 띄우지 않는다.
    public var follows: Bool

    public init(id: Int, _ body: Body, depth: Int = 0, quote: Int = 0, under: Int? = nil, follows: Bool = false) {
        self.id = id
        self.body = body
        self.depth = depth
        self.quote = quote
        self.under = under
        self.follows = follows
    }

    public enum Body: Sendable, Hashable {
        case heading(Heading)
        case paragraph(Inline)
        case item(Mark, Inline)
        case callout(Callout)
        case code(Code)
        case table(Table)
        case picture(Picture)
        case rule
        /// 세로로 내려가는 단계(```flow)
        case steps([Step])
        case chart(Chart)
        /// 보통 글로 풀어 쓴 수식
        case math(String)
    }

    /// 목록 항목 앞의 표시.
    public enum Mark: Sendable, Hashable {
        case dot
        case number(Int)
        case check(Bool)
    }

    public struct Heading: Sendable, Hashable {
        /// 1(가장 큼) ~ 4(본문 크기)
        public var level: Int
        public var text: Inline
        /// 누르면 아래가 펼쳐지는 머리("기술 메모" 같은 것)
        public var folds: Bool

        public init(level: Int, text: Inline, folds: Bool = false) {
            self.level = level
            self.text = text
            self.folds = folds
        }
    }

    public struct Callout: Sendable, Hashable {
        public enum Kind: String, Sendable, Hashable { case key, warn, tip, note }
        public var kind: Kind
        /// 글에 적힌 이름. 없으면 화면이 종류에 맞는 말을 쓴다.
        public var label: String?
        public var text: Inline

        public init(kind: Kind, label: String? = nil, text: Inline) {
            self.kind = kind
            self.label = label
            self.text = text
        }
    }

    public struct Code: Sendable, Hashable {
        public var language: String?
        public var text: String
        /// 닫는 표시가 아직 오지 않았다.
        public var open: Bool

        public init(language: String? = nil, text: String, open: Bool = false) {
            self.language = language
            self.text = text
            self.open = open
        }
    }

    public struct Table: Sendable, Hashable {
        public enum Align: Sendable, Hashable { case leading, center, trailing }
        public var head: [Inline]?
        public var rows: [[Inline]]
        /// 칸마다의 맞춤. 적혀 있지 않으면 nil 이고, 화면이 숫자 칸을 오른쪽으로 맞춘다.
        public var align: [Align?]

        public init(head: [Inline]?, rows: [[Inline]], align: [Align?] = []) {
            self.head = head
            self.rows = rows
            self.align = align
        }

        public var columns: Int { max(head?.count ?? 0, rows.lazy.map(\.count).max() ?? 0) }
    }

    public struct Picture: Sendable, Hashable {
        public var source: String
        public var alt: String
        /// 그림을 누르면 갈 곳
        public var link: String?

        public init(source: String, alt: String = "", link: String? = nil) {
            self.source = source
            self.alt = alt
            self.link = link
        }
    }

    public struct Step: Sendable, Hashable {
        public var title: Inline
        public var more: Inline?
        public var branches: [Step]

        public init(title: Inline, more: Inline? = nil, branches: [Step] = []) {
            self.title = title
            self.more = more
            self.branches = branches
        }
    }
}

/// 한 줄 안의 글. 꾸밈이 같은 조각끼리 이어져 있고, 마크다운 기호는 이미 빠져 있다.
public nonisolated struct Inline: Sendable, Hashable, ExpressibleByStringLiteral {
    public var pieces: [Piece]

    public init(_ pieces: [Piece] = []) { self.pieces = pieces }
    public init(_ text: String) { pieces = text.isEmpty ? [] : [Piece(text)] }
    public init(stringLiteral value: String) { self.init(value) }

    /// 꾸밈 없는 글.
    public var plain: String {
        pieces.count == 1 ? pieces[0].text : pieces.reduce(into: "") { $0 += $1.text }
    }
    public var isEmpty: Bool { pieces.allSatisfy(\.text.isEmpty) }
}

/// 꾸밈이 같은 글 한 조각.
public nonisolated struct Piece: Sendable, Hashable {
    public struct Style: OptionSet, Sendable, Hashable {
        public let rawValue: UInt8
        public init(rawValue: UInt8) { self.rawValue = rawValue }
        public static let bold = Style(rawValue: 1)
        public static let italic = Style(rawValue: 2)
        public static let strike = Style(rawValue: 4)
        public static let code = Style(rawValue: 8)
        public static let math = Style(rawValue: 16)
        public static let raised = Style(rawValue: 32)
        public static let lowered = Style(rawValue: 64)
        /// 형광펜
        public static let marked = Style(rawValue: 128)
    }

    public var text: String
    public var style: Style
    /// 누르면 갈 곳. 보이는 글이 줄인 주소여도 여기에는 온전한 주소가 있다.
    public var link: String?

    public init(_ text: String, _ style: Style = [], link: String? = nil) {
        self.text = text
        self.style = style
        self.link = link
    }
}
