import Foundation

/// 내 허용이나 선택을 기다리는 카드.
public struct Ask: Readable, Identifiable {
    public enum Kind: Sendable, Hashable {
        /// 파일, 명령, 설치 같은 일을 하기 전의 허용.
        case allow
        /// 만든 것을 실제로 올리기.
        case ship
        /// 열쇠나 비밀번호를 쓰기.
        case key
        /// 시작하기 전에 계획을 보여 주는 것.
        case brief
        /// 여럿 가운데 하나 고르기. 고를 것은 스레드의 `Need` 가 들고 있다.
        case choose
        /// 사람만 할 수 있는 일(Mac 에서 직접).
        case byHand
        /// 한꺼번에 답할 수 없는 중요한 일.
        case weighty
    }

    /// 단추 하나. 누르면 `answer` 를 그대로 보낸다.
    public struct Choice: Sendable, Hashable, Identifiable {
        public var answer: Answer
        public var label: String
        /// 으뜸 단추. 카드마다 하나.
        public var isMain: Bool
        public var id: Answer { answer }
    }

    public enum Answer: Sendable, Hashable {
        case deny
        case allow(Span)
        /// 고르는 카드의 몇 번째(0부터).
        case pick(Int)
        /// 고르는 카드에 말로 답하기.
        case words(String)
    }

    /// 허용이 어디까지 가나.
    public enum Span: Sendable, Hashable {
        case once, job, always
        /// 카드가 정한 대로. 기억하는 카드면 본체가 다음부터 묻지 않는다.
        case asTold
    }

    public struct Row: Sendable, Hashable, Identifiable {
        public var name: String
        public var value: String
        public var id: String { name }
    }

    /// 어느 앱에서 온 부탁인가(다른 앱의 AI 가 물어볼 때).
    public struct Origin: Sendable, Hashable {
        public var app: String?
        public var name: String?
        public var place: String?
    }

    public let id: Int
    public var kind: Kind
    /// 무엇을 물어보나. 한 문장.
    public var title: String
    public var why: String?
    /// 하려는 것을 있는 그대로(명령, 파일). 펼쳤을 때만 보인다.
    public var exact: String?
    public var detail: String?
    public var does: [String]
    public var ifYes: String?
    public var ifNo: String?
    public var rows: [Row]
    /// 시작 전 카드: 부탁한 것과 가까운가.
    public var isNear: Bool?
    public var aside: String?
    public var fixLabel: String?
    public var choices: [Choice]
    public var minutesLeft: Int?
    public var job: Int?
    public var jobTitle: String?
    public var step: String?
    public var origin: Origin?
    public var thread: Int?
    /// 본체가 만들어 준 카드. 있으면 말과 단추를 여기서 짓지 않는다.
    public var card: Need?

    /// 화면이 그리는 카드.
    public var need: Need { card ?? Need(self) }

    public init?(_ json: JSON) {
        guard let id = json.ref else { return nil }
        self.id = id
        let kind = Self.kind(json)
        self.kind = kind
        title = json["say"].line ?? json["title"].line ?? say("허용할까요?")
        why = json["why"].line
        exact = json["what"].text
        detail = json["detail"].text
        does = (json["does"].texts.isEmpty ? [json["does"].text].compactMap(\.self) : json["does"].texts).compactMap(Plain.line)
        ifYes = json["if_yes"].line
        ifNo = json["if_no"].line
        rows = json["brief"].list.compactMap { row in
            guard let name = row["k"].line, let value = row["v"].line else { return nil }
            return Row(name: name, value: value)
        }
        isNear = json["side"]["near"].bool
        aside = json["side"]["text"].line
        fixLabel = json["fix_label"].line
        choices = Self.choices(json, kind: kind)
        minutesLeft = json["left_min"].int
        job = json["job"].ref
        jobTitle = json["job"]["title"].line
        step = json["job"]["step"].line ?? json["job"]["part"].line
        let src = json["src"]
        origin = src.on ? Origin(app: src["app"].text, name: src["label"].line, place: src["where"].line) : nil
        thread = json["thread"].ref
        card = json["card"].one()
    }

    private static func kind(_ json: JSON) -> Kind {
        if json["mac"].on { return .byHand }
        return switch json["kind"].text ?? "" {
        case "올리기": .ship
        case "키": .key
        case "고르기": .choose
        case "시작 전": .brief
        case "Mac에서 직접": .byHand
        case "중요한 작업", "플롭 직접 전송", "플롭 본문 변경": .weighty
        default: json["brief"].on ? .brief : .allow
        }
    }

    /// 단추의 차례는 약한 것부터 센 것까지, 으뜸이 맨 뒤(오른쪽)다.
    private static func choices(_ json: JSON, kind: Kind) -> [Choice] {
        let no = json["no_label"].line, yes = json["yes_label"].line
        func deny(_ label: String, main: Bool = false) -> Choice { Choice(answer: .deny, label: label, isMain: main) }
        func allow(_ span: Span, _ label: String, main: Bool = false) -> Choice { Choice(answer: .allow(span), label: label, isMain: main) }
        switch kind {
        case .byHand, .choose:
            return []
        case .ship:
            return [deny(no ?? say("나중에")), allow(.asTold, yes ?? say("올리기"), main: true)]
        case .key:
            return [
                deny(no ?? say("거절")), allow(.always, say("늘")), allow(.job, say("이 일 동안")), allow(.once, say("이번만"), main: true),
            ]
        case .brief:
            // 부탁과 먼 계획이면 멈추는 쪽이 으뜸이다
            let near = json["side"]["near"].bool ?? true
            let (stop, go) = (deny(no ?? say("멈추기"), main: !near), allow(.asTold, yes ?? say("시작"), main: near))
            return near ? [stop, go] : [go, stop]
        case .weighty:
            return [deny(no ?? say("거절")), allow(.once, yes ?? say("허용"), main: true)]
        case .allow:
            guard json["remember"].on else { return [deny(no ?? say("거절")), allow(.asTold, yes ?? say("허용"), main: true)] }
            if json["can_always"].on {
                return [deny(no ?? say("거절")), allow(.always, say("늘 허용")), allow(.once, say("이번만"), main: true)]
            }
            return [deny(no ?? say("거절")), allow(.once, say("이번만")), allow(.asTold, yes ?? say("허용"), main: true)]
        }
    }

    /// 여럿을 한 번에 답할 때 끼워도 되나.
    public var canGroup: Bool { kind == .allow && origin == nil }
}
