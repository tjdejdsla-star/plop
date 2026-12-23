import Foundation

/// 본체가 준 글에서 만드는 값. 꼭 있어야 하는 칸이 없으면 만들지 않고, 나머지 칸은 없어도 비어 있을 뿐이다.
public protocol Readable: Sendable, Equatable {
    init?(_ json: JSON)
}

extension JSON {
    /// 읽을 수 있는 것만 모은 목록. 하나가 이상해도 나머지는 남는다.
    public func all<T: Readable>(_ kind: T.Type = T.self) -> [T] { list.compactMap { T($0) } }

    /// 있으면 읽고, 없으면 nil.
    public func one<T: Readable>(_ kind: T.Type = T.self) -> T? { isNull ? nil : T(self) }

    /// 번호. 12, "12", {"id": 12} 세 꼴로 온다.
    public var ref: Int? { int ?? self["id"].int }

    /// "m12", "ask:3" 처럼 앞에 글이 붙은 번호.
    public var tail: Int? {
        if let int { return int }
        guard let digits = text?.reversed().prefix(while: \.isNumber), !digits.isEmpty else { return nil }
        return Int(String(digits.reversed()))
    }

    /// 있고 없고만 뜻이 있는 칸(시각이나 글로 "켜짐"을 알리기도 한다).
    public var on: Bool {
        switch self {
        case .null: false
        case .bool(let b): b
        case .int(let i): i != 0
        case .double(let d): d != 0
        case .string(let s): !s.isEmpty
        case .array(let a): !a.isEmpty
        case .object(let o): !o.isEmpty
        }
    }

    /// 1970년부터 센 초로 온 시각.
    public var date: Date? {
        switch self {
        case .int, .double: double.flatMap { $0 > 0 ? Date(timeIntervalSince1970: $0) : nil }
        case .string(let s): Date(said: s)
        default: nil
        }
    }

    /// 화면에 그대로 보일 한 줄. 길, 명령, 기호를 걷은 것.
    public var line: String? { text.flatMap(Plain.line) }
}

extension Date {
    /// "2026-12-23 20:41" 이나 "2026-12-23T20:41:05" 처럼 컴퓨터의 시각으로 적힌 글. 뒤에 "+09:00" 이 붙으면 그 시차로 읽는다.
    /// 목록에 수백 번 불려서 DateFormatter 를 쓰지 않는다.
    public init?(said text: String) {
        var parts: [Int32] = []
        var open = false
        var shift: Int?
        for (i, b) in text.utf8.enumerated() {
            guard b >= 0x30, b <= 0x39 else {
                open = false
                guard parts.count > 3, b == UInt8(ascii: "+") || b == UInt8(ascii: "-") || b == UInt8(ascii: "Z") else { continue }
                shift = Self.shift(text.utf8.dropFirst(i))
                break
            }
            if !open {
                parts.append(0)
                open = true
            }
            // 초 아래는 버린다
            if parts.count > 6 { continue }
            guard parts[parts.count - 1] < 100_000 else { return nil }
            parts[parts.count - 1] = parts[parts.count - 1] * 10 + Int32(b - 0x30)
        }
        guard parts.count >= 3, (1...12).contains(parts[1]), (1...31).contains(parts[2]) else { return nil }
        var t = tm()
        t.tm_year = parts[0] - 1900
        t.tm_mon = parts[1] - 1
        t.tm_mday = parts[2]
        t.tm_hour = parts.count > 3 ? parts[3] : 0
        t.tm_min = parts.count > 4 ? parts[4] : 0
        t.tm_sec = parts.count > 5 ? parts[5] : 0
        t.tm_isdst = -1
        let seconds = shift.map { timegm(&t) - $0 } ?? mktime(&t)
        guard seconds != -1 else { return nil }
        self.init(timeIntervalSince1970: TimeInterval(seconds))
    }

    /// "+09:00", "-0330", "Z" 를 초로.
    private static func shift(_ text: Substring.UTF8View) -> Int {
        let digits = text.compactMap { $0 >= 0x30 && $0 <= 0x39 ? Int($0 - 0x30) : nil }
        guard digits.count > 1 else { return 0 }
        let minutes = (digits[0] * 10 + digits[1]) * 60 + (digits.count > 3 ? digits[2] * 10 + digits[3] : 0)
        return text.first == UInt8(ascii: "-") ? -minutes * 60 : minutes * 60
    }

    /// 날과 때가 따로 온 것.
    public init?(day: String?, time: String?) {
        guard let day else { return nil }
        self.init(said: time.map { "\(day) \($0)" } ?? day)
    }
}

/// 이 꾸러미의 사전에서 찾은 말.
func say(_ text: String.LocalizationValue) -> String {
    String(localized: text, bundle: .module)
}
