import Foundation

/// 나에 대해 plop 이 기억하는 것.
public struct AboutMe: Readable {
    public struct Fact: Sendable, Equatable, Identifiable {
        public var id: Int
        public var text: String
        public var kind: String
        public var kindName: String?
        /// 어떻게 알게 됐는지("대화에서 알아챔"). 설정에서 손수 적은 것은 비운다: 줄마다 같은 말이 되풀이된다.
        public var source: String?
        public var isPinned: Bool

        /// 본체가 받기 전에 먼저 보일 것.
        public init(id: Int, text: String, kind: String, kindName: String?, source: String? = nil, isPinned: Bool = false) {
            (self.id, self.text, self.kind, self.kindName, self.source, self.isPinned) = (id, text, kind, kindName, source, isPinned)
        }
    }

    public struct Kind: Sendable, Equatable, Identifiable {
        public var id: String
        public var name: String

        public init(id: String, name: String) { (self.id, self.name) = (id, name) }
    }

    /// 대화에서 알아챈 것을 어떻게 하나.
    public enum Learning: String, Sendable, CaseIterable { case auto, ask, off }

    public var isOn: Bool
    public var learning: Learning
    public var facts: [Fact]
    /// 기억할지 물어볼 것.
    public var maybe: [Fact]
    /// 방금 잊은 것을 되살릴 수 있는 수.
    public var forgotten: Int
    public var kinds: [Kind]

    public init?(_ json: JSON) {
        guard case .object = json, case .array = json["items"] else { return nil }
        isOn = json["on"].on
        learning = json["learn"].text.flatMap(Learning.init) ?? .auto
        facts = json["items"].list.compactMap(Self.fact)
        maybe = json["maybe"].list.compactMap(Self.fact)
        forgotten = json["undo"].int ?? 0
        kinds = json["kinds"].list.compactMap { k in
            guard let id = k["id"].text, let name = k["label"].line else { return nil }
            return Kind(id: id, name: name)
        }
    }

    private static func fact(_ json: JSON) -> Fact? {
        guard let id = json["id"].int, let text = json["text"].line else { return nil }
        return Fact(
            id: id, text: text, kind: json["kind"].text ?? "etc", kindName: json["kind_label"].line, source: ["sheet", "screen"].contains(json["src"].text) ? nil : json["src_label"].line,
            isPinned: json["pin"].on)
    }
}

/// 본체가 말하는 언어.
public enum Language: String, Sendable, CaseIterable {
    case system = "auto"
    case korean = "ko"
    case english = "en"
}

/// 본체가 이 Mac 에서 할 수 있게 열려 있는 것. 폰에서는 알 수 없다.
public struct Access: Readable {
    /// 앞에 두고 켜는 자리의 이름. 본체가 여는 화면과 같다.
    public enum Door: String, Sendable, CaseIterable { case accessibility, screen, files, automation }

    public var canPress: Bool
    public var canSee: Bool
    /// 아직 묻지 않았으면 nil.
    public var canRead: Bool?
    /// 앱을 대신 누르는 권한은 macOS 마다 이름이 다르다.
    public var pressName: String?
    /// 그 권한이 켜기 한 번으로 되지 않는다. 사람이 목록에 + 로 더해야 한다.
    public var isByHand: Bool
    /// 권한을 받을 프로그램(본체)의 번호.
    public var pid: Int?

    public init?(_ json: JSON) {
        guard case .object = json, json["accessibility"].bool != nil else { return nil }
        canPress = json["accessibility"].on
        canSee = json["screen"].on
        canRead = json["files"].bool
        pressName = json["control"]["name"].line
        isByHand = json["control"]["quick"].bool == false
        pid = json["pid"].int
    }

    /// 켜져 있나. 앱마다 따로 켜거나 아직 묻지 않아 알 수 없으면 nil.
    public func isOpen(_ door: Door) -> Bool? {
        switch door {
        case .accessibility: canPress
        case .screen: canSee
        case .files: canRead
        case .automation: nil
        }
    }
}
