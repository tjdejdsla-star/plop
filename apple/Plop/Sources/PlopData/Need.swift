import Foundation

/// 내게 바라는 것 하나. 허용, 고르기, 올리기, 합치기, 소식의 물음까지 어디서 온 것이든 이 모양 하나로 그린다.
public struct Need: Readable, Identifiable {
    public enum Kind: String, Sendable {
        case ask, pick, ship, check, stuck, phone, signal, memo
        case addon = "addon_plan"
        /// 원본에 못 들어간 일.
        case merge
        /// 답이 없어 건너뛴 일.
        case missed
        /// 답을 기다리는 말.
        case message
    }

    public struct Act: Readable, Hashable, Identifiable {
        public enum Move: Sendable, Hashable {
            case call(Call)
            /// 쓰는 칸을 열어 말로 답하기.
            case write
            /// 폰에서 할 일(전화, 문자, 길 찾기 같은 것).
            case phone(op: String, args: JSON, back: Call?)
            /// 누를 수 없다(이유는 글에 있다).
            case none
        }

        public let id: String
        public var label: String
        public var sub: String?
        /// plop 이 권하는 것.
        public var isBest: Bool
        /// 아래 작은 글로 두는 것.
        public var isTucked: Bool
        public var move: Move
        /// 누르고 이만큼(초) 뒤에 한다. 그동안 거둘 수 있다.
        public var delay: Int?
        /// 고르기 앞에 열어 볼 수 있는 결과(여러 AI 가 낸 안).
        public var job: Int?

        /// 이번 한 번만. 으뜸 단추의 바로 왼쪽에 옅게 놓인다.
        public var isOnce: Bool { id == "once" }

        init(id: String, label: String, sub: String? = nil, isBest: Bool = false, isTucked: Bool = false, move: Move) {
            self.id = id
            self.label = label
            self.sub = sub
            self.isBest = isBest
            self.isTucked = isTucked
            self.move = move
        }
    }

    /// 접어 두는 원래 명령이나 주소. "명령 보기"를 누르면 그 자리에서 펼친다.
    public struct Exact: Sendable, Hashable {
        public var name: String
        public var text: String
    }

    /// 카드 안에서 한 줄로 답하기.
    public struct Write: Sendable, Equatable {
        /// 빈 칸에 흐리게 적어 두는 말.
        public var hint: String
        var path: String
        var key: String
        var body: JSON = [:]
        /// 시작하기 전에 내용을 고쳐 적는 칸.
        public var fixes: Bool { key == "fix" }

        public func call(_ text: String) -> Call? {
            var all = body.fields
            all[key] = .string(text)
            return API.given(path: path, body: .object(all))
        }
    }

    /// 누른 것을 몇 초 기다렸다 한다. 그동안 거둘 수 있다.
    public struct Hold: Readable {
        public var ends: Date
        var words: String
        public var undo: Call?

        /// 남은 초를 넣은 말.
        public func line(left: Int) -> String { words.replacing("{n}", with: String(max(0, left))) }
    }

    /// X 를 누르면 부를 것.
    public struct Close: Sendable, Equatable {
        public var call: Call
        public var undo: Call?
    }

    /// 다른 스레드와 같은 것을 고치고 있다.
    public struct Clash: Sendable, Hashable {
        public var text: String
        public var sub: String?
        public var ais: [AI]
    }

    /// 이 카드의 이름. "ask:12", "mine:m3", "site:7", "msg:4"
    public var ref: String
    public var kind: Kind
    public var text: String
    /// 누르면 생기는 일 한 줄.
    public var line: String?
    /// 스레드 목록에 보일 짧은 말.
    public var sub: String?
    public var exact: Exact?
    /// 단추를 누르면 무엇이 바뀌고 무엇이 그대로인지.
    public var effect: String?
    /// 여럿 가운데 고르는 꼴. 단추가 아니라 줄로 보인다.
    public var isChoice = false
    public var acts: [Act] = []
    public var shows: [Show] = []
    public var write: Write?
    public var hold: Hold?
    public var close: Close?
    /// 답을 기다리는 마지막 때.
    public var until: Date?
    /// "모두 이번만"에 든다.
    public var isBatch = false
    public var job: Int?
    public var memo: Int?
    public var step: String?
    /// 시안을 펼쳐 고른다.
    public var opensDrafts = false
    /// 어디서 보면 되는지.
    public var place: String?
    public var placeLabel: String?
    public var web: URL?
    public var clash: Clash?
    /// 답을 기다리는 말에 든 작은 카드.
    public var card: Card?

    public var id: String { ref }

    init(ref: String, kind: Kind, text: String) {
        self.ref = ref
        self.kind = kind
        self.text = text
    }
}

public extension Need {
    /// 허용을 기다리는 물음의 번호.
    var ask: Int? { number("ask:") }
    /// 확인할 것의 번호.
    var check: Int? { number("mine:") }
    var message: Int? { number("msg:") }

    private func number(_ head: String) -> Int? { ref.hasPrefix(head) ? JSON.string(ref).tail : nil }

    /// 으뜸 단추. 고르는 카드면 권하는 것.
    var main: Act? {
        let shown = acts.filter { !$0.isTucked }
        return isChoice ? shown.first(where: \.isBest) ?? shown.first : shown.first
    }

    /// 스레드와 물음 목록이 같은 카드를 들고 있는데 한쪽이 덜 적었을 때 빈칸만 채운다.
    mutating func fill(from other: Need) {
        line = line ?? other.line
        exact = exact ?? other.exact
        write = write ?? other.write
        hold = hold ?? other.hold
        close = close ?? other.close
        until = until ?? other.until
        isBatch = isBatch || other.isBatch
        if acts.isEmpty { acts = other.acts }
    }
}

// MARK: 읽기

extension Need {
    public init?(_ json: JSON) {
        guard let text = json["text"].line else { return nil }
        self.init(ref: json["ref"].text ?? text, kind: json["kind"].text.flatMap(Kind.init) ?? .check, text: text)
        // 옛 본체는 같은 말을 note 로 준다
        line = json["line"].line ?? json["note"].line
        sub = json["sub"].line
        effect = json["press"].line
        exact = json["detail"].text.map { Exact(name: json["detail_label"].line ?? say("명령"), text: $0) }
        isChoice = json["form"].text == "choose"
        acts = json["acts"].all()
        shows = json["show"].all()
        write = Write(json["write"])
        hold = json["hold"].one()
        close = Close(json["close"]) ?? Close(dropping: check)
        until = json["until"].date
        isBatch = json["batch"].on
        job = json["job"].ref ?? number("job:")
        memo = json["memo"].ref
        step = json["step"].line
        opensDrafts = json["open"].text == "drafts"
        let place = json["where"]
        self.place = place["how"].line
        placeLabel = place["label"].line
        web = place["url"].text.flatMap(Web.init)?.url
        let c = json["clash"]
        clash = c["text"].line.map { Clash(text: $0, sub: c["sub"].line, ais: c["ai"].texts.compactMap { AI(engine: $0) }) }
    }
}

extension Need.Act {
    public init?(_ json: JSON) {
        guard let label = json["label"].line else { return nil }
        let (call, phone) = (json["call"], json["phone"])
        let move: Move =
            if let op = phone["op"].text {
                .phone(op: op, args: phone["args"], back: API.given(path: phone["back"]["path"].text, body: phone["back"]["body"]))
            } else if json["open"].text == "compose" {
                .write
            } else {
                API.given(path: call["path"].text, body: call["body"]).map(Move.call) ?? .none
            }
        self.init(
            id: json["id"].text ?? label, label: label, sub: json["sub"].line, isBest: json["rec"].on, isTucked: json["place"].text == "more",
            move: move)
        delay = call["body"]["after"].int.flatMap { $0 > 0 ? $0 : nil }
        job = json["job"].ref
    }
}

extension Need.Write {
    init?(_ json: JSON) {
        guard let path = json["path"].text, let key = json["key"].text else { return nil }
        self.init(hint: json["hint"].line ?? say("다르게 쓰기"), path: path, key: key, body: json["body"])
    }
}

extension Need.Close {
    init?(_ json: JSON) {
        guard let call = API.given(path: json["path"].text, body: json["body"]) else { return nil }
        self.init(call: call, undo: API.given(path: json["undo"]["path"].text, body: json["undo"]["body"]))
    }

    /// 확인할 것은 닫는 길을 따로 적어 주지 않던 본체에서도 닫을 수 있다.
    init?(dropping todo: Int?) {
        guard let todo else { return nil }
        self.init(call: API.drop(todo: todo), undo: API.check(todo: todo, done: false))
    }
}

extension Need.Hold {
    public init?(_ json: JSON) {
        guard let words = json["text"].line, let left = json["left"].double else { return nil }
        // 폰과 컴퓨터의 시계가 몇 초 어긋날 수 있어 남은 초로 센다. 한참 지난 것은 디스크에 남아 있던 옛 소식이다
        let said = json["until"].date ?? .distantFuture
        ends = said < .now.addingTimeInterval(-60) ? said : .now.addingTimeInterval(left)
        self.words = words
        undo = API.given(path: json["undo"]["path"].text, body: json["undo"]["body"])
    }

    /// 본체가 받았다고 하기 전에 먼저 보일 것.
    public init(_ seconds: Int, undo: Call?) {
        self.init(ends: .now.addingTimeInterval(Double(seconds)), words: say("{n}초 뒤에 할게요"), undo: undo)
    }
}

// MARK: 카드 모양을 주지 않는 본체의 물음

extension Need {
    init(_ ask: Ask) {
        self.init(ref: "ask:\(ask.id)", kind: ask.kind == .ship ? .ship : .ask, text: ask.title)
        line = ask.ifYes ?? ask.why ?? ask.does.first
        step = ask.step
        job = ask.job
        acts = (ask.choices.filter(\.isMain) + ask.choices.filter { !$0.isMain }).map { choice in
            Act(
                id: Self.name(choice), label: choice.label, isTucked: choice.answer == .allow(.always),
                move: .call(API.answer(ask: ask.id, choice.answer)))
        }
        let rows = ask.rows.map { "\($0.name): \($0.value)" }
        if rows.isEmpty {
            exact = (ask.detail ?? ask.exact).map { Exact(name: say("명령"), text: $0) }
        } else {
            exact = Exact(name: say("내용"), text: (rows + [ask.aside].compactMap(\.self)).joined(separator: "\n"))
        }
        if ask.kind == .brief {
            write = Write(hint: ask.fixLabel ?? say("이렇게 고쳐서 시작"), path: "/ask/\(ask.id)", key: "fix", body: ["allow": true])
        } else if ask.kind == .choose {
            write = Write(hint: say("다르게 쓰기"), path: "/ask/\(ask.id)", key: "text")
        }
        // 분이 바뀔 때만 달라지게
        until = ask.minutesLeft.map { Date(timeIntervalSince1970: ((Date.now.timeIntervalSince1970 / 60).rounded(.down) + Double($0)) * 60) }
    }

    private static func name(_ choice: Ask.Choice) -> String {
        switch choice.answer {
        case .deny: "deny"
        case .allow(.once): choice.isMain ? "allow" : "once"
        case .allow(.always): "always"
        case .allow(.job): "job"
        case .allow(.asTold): "allow"
        case .pick(let n): "o\(n)"
        case .words: "words"
        }
    }

    /// 답을 기다리는 말. 보기가 있으면 고르고, 없으면 적어서 답한다.
    init(_ news: News) {
        let (first, rest) = Self.halves(news.text)
        self.init(ref: "msg:\(news.id)", kind: .message, text: first ?? news.card?.title ?? say("답을 기다려요"))
        line = rest
        acts = news.options.enumerated().map { i, label in
            Act(id: "o\(i)", label: label, move: .call(API.reply(message: news.id, option: i)))
        }
        // 둘뿐이면 단추 둘이 더 빠르다
        isChoice = acts.count > 2
        write = Write(hint: acts.isEmpty ? say("답하기") : say("다르게 쓰기"), path: "/msg/\(news.id)/reply", key: "text")
        close = Close(call: API.close(message: news.id), undo: API.close(message: news.id, undo: true))
        card = news.card
    }

    /// 첫 줄은 물음, 나머지는 그 아래 글.
    private static func halves(_ text: String) -> (String?, String?) {
        let cut = text.firstIndex(where: \.isNewline) ?? text.endIndex
        let rest = text[cut...].trimmingCharacters(in: .whitespacesAndNewlines)
        return (cut == text.startIndex ? nil : String(text[..<cut]), rest.isEmpty ? nil : rest)
    }
}
