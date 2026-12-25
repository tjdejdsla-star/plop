import Foundation
import PlopData

/// 본체가 지금 알리라고 한 것.
public nonisolated struct Ring: Readable {
    public enum Kind: Sendable, Hashable { case ask, turn, done, failed, news, clear, night, other(String) }
    public var kind: Kind
    public var title: String
    public var text: String
    /// 이것으로 거두거나 덮어쓴다.
    public var names: [String]
    public var thread: Int?
    public var job: Int?
    /// 얼마나 급한가: 1 답 기다림, 2 때 됨, 3 문제, 4 끝남, 5 조용한 보고, 6 소식.
    public var level: Int
    /// 누르면 갈 데("ask:12", "thread:3").
    public var open: String?
    public var ask: Int?
    public var message: Int?
    /// 무엇을 하려는지 쉬운 말로.
    public var plain: String?
    /// 답을 기다리는 말.
    public var isWaiting: Bool
    /// 어떤 말인가("alert", "report", "ask", …).
    public var said: String?
    /// 이번만이 따로 없는 물음.
    public var isTwo: Bool
    /// 컴퓨터 앞에서 직접 해야 하는 일.
    public var isHere: Bool
    /// 받는 사람이나 내용을 열어 보고 정해야 하는 물음. 알림에서 허용하게 두지 않는다.
    public var needsLook: Bool
    /// 곧 닫힌다고 한 번 더 알리는 것.
    public var isClosing: Bool
    /// 첫 화면에서 바로 답한 것. 알릴 까닭이 없다.
    public var isQuick: Bool

    public init?(_ json: JSON) {
        guard let said = json["kind"].text else { return nil }
        kind =
            switch said {
            case "ask": .ask
            case "turn": .turn
            case "done": .done
            case "failed": .failed
            case "msg", "news": .news
            case "clear": .clear
            case "night": .night
            default: .other(said)
            }
        title = json["title"].line ?? "plop"
        text = json["text"].text.flatMap(Plain.text) ?? ""
        let extra = json["extra"].on ? json["extra"] : json
        names = extra["nids"].texts + [extra["nid"].text].compactMap(\.self)
        let id = extra["id"].int
        thread = extra["thread"].ref
        job = extra["job"].ref ?? (kind == .done || kind == .failed ? id : nil)
        ask = kind == .ask ? id : nil
        message = kind == .news ? id : nil
        level = extra["level"].int ?? (kind == .ask || kind == .turn ? 1 : kind == .failed ? 3 : kind == .news ? 6 : 4)
        open = extra["open"].text
        plain = extra["say"].line
        isWaiting = extra["waiting"].on
        self.said = kind == .news ? extra["kind"].text : nil
        isTwo = extra["two"].on
        isHere = extra["mac"].on
        needsLook = extra["kind"].text.map(Self.looked.contains) ?? false
        isClosing = extra["closing"].on
        isQuick = extra["quick"].on
    }

    /// 본체의 `permissions::look_first` 와 같다.
    private static let looked: Set<String> = ["중요한 작업", "키", "올리기", "고르기", "플롭 직접 전송", "플롭 본문 변경", "시작 전"]
}
