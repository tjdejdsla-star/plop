import Foundation

extension JSON {
    /// UTF-8 글을 읽는다. 끊겼거나 틀린 글이면 nil.
    public init?(reading data: Data) {
        let read = data.withUnsafeBytes { raw -> JSON? in
            var reader = Reader(raw.bindMemory(to: UInt8.self))
            return try? reader.whole()
        }
        guard let read else { return nil }
        self = read
    }

    public init?(reading text: String) {
        self.init(reading: Data(text.utf8))
    }
}

private let quote = UInt8(ascii: "\"")
private let slash = UInt8(ascii: "\\")

/// 앞에서부터 한 번에 읽어 나간다. 상태 하나가 1MB 를 넘기도 해서 Foundation 을 거치지 않고 바이트를 바로 본다.
private struct Reader {
    struct Broken: Error {}
    /// 이보다 깊이 든 글은 읽지 않는다. 작은 스레드의 스택이 넘치면 앱이 꺼진다.
    static let deepest = 128

    private let bytes: UnsafeBufferPointer<UInt8>
    private var at = 0
    private var depth = 0

    init(_ bytes: UnsafeBufferPointer<UInt8>) {
        self.bytes = bytes
    }

    mutating func whole() throws(Broken) -> JSON {
        let value = try value()
        blank()
        guard at == bytes.count else { throw Broken() }
        return value
    }

    // MARK: 낱개

    private mutating func value() throws(Broken) -> JSON {
        blank()
        guard at < bytes.count else { throw Broken() }
        switch bytes[at] {
        case UInt8(ascii: "{"): return try object()
        case UInt8(ascii: "["): return try array()
        case quote: return .string(try string())
        case UInt8(ascii: "t"): return try word("true", .bool(true))
        case UInt8(ascii: "f"): return try word("false", .bool(false))
        case UInt8(ascii: "n"): return try word("null", .null)
        default: return try number()
        }
    }

    private mutating func word(_ word: StaticString, _ value: JSON) throws(Broken) -> JSON {
        let size = word.utf8CodeUnitCount
        guard at + size <= bytes.count else { throw Broken() }
        for i in 0..<size where bytes[at + i] != word.utf8Start[i] { throw Broken() }
        at += size
        return value
    }

    private mutating func object() throws(Broken) -> JSON {
        try enter()
        var fields = [String: JSON](minimumCapacity: 8)
        blank()
        if !take("}") {
            repeat {
                blank()
                guard at < bytes.count, bytes[at] == quote else { throw Broken() }
                let key = try string()
                blank()
                guard take(":") else { throw Broken() }
                fields[key] = try value()
                blank()
            } while take(",")
            guard take("}") else { throw Broken() }
        }
        depth -= 1
        return .object(fields)
    }

    private mutating func array() throws(Broken) -> JSON {
        try enter()
        var items: [JSON] = []
        blank()
        if !take("]") {
            repeat {
                items.append(try value())
                blank()
            } while take(",")
            guard take("]") else { throw Broken() }
        }
        depth -= 1
        return .array(items)
    }

    private mutating func enter() throws(Broken) {
        at += 1
        depth += 1
        guard depth <= Self.deepest else { throw Broken() }
    }

    private mutating func take(_ mark: Unicode.Scalar) -> Bool {
        guard at < bytes.count, bytes[at] == UInt8(ascii: mark) else { return false }
        at += 1
        return true
    }

    private mutating func blank() {
        while at < bytes.count, bytes[at] == 0x20 || bytes[at] == 0x0A || bytes[at] == 0x0D || bytes[at] == 0x09 { at += 1 }
    }

    // MARK: 글

    private mutating func string() throws(Broken) -> String {
        at += 1
        let start = at
        run()
        guard at < bytes.count else { throw Broken() }
        if bytes[at] == slash { return try escaped(from: start) }
        at += 1
        return text(start, at - 1)
    }

    private func text(_ start: Int, _ end: Int) -> String {
        String(decoding: UnsafeBufferPointer(rebasing: bytes[start..<end]), as: UTF8.self)
    }

    /// 따옴표나 역빗금 앞까지 간다. 대화 글이 길어서 여덟 글자씩 본다.
    private mutating func run() {
        guard let base = bytes.baseAddress else { return }
        let ones: UInt64 = 0x0101_0101_0101_0101
        let tops: UInt64 = 0x8080_8080_8080_8080
        while at + 8 <= bytes.count {
            let eight = UInt64(littleEndian: UnsafeRawPointer(base + at).loadUnaligned(as: UInt64.self))
            let q = eight ^ (ones &* UInt64(quote))
            let s = eight ^ (ones &* UInt64(slash))
            let hit = ((q &- ones) & ~q & tops) | ((s &- ones) & ~s & tops)
            guard hit == 0 else {
                at += hit.trailingZeroBitCount / 8
                return
            }
            at += 8
        }
        while at < bytes.count, bytes[at] != quote, bytes[at] != slash { at += 1 }
    }

    private mutating func escaped(from start: Int) throws(Broken) -> String {
        var out = [UInt8](bytes[start..<at])
        while at < bytes.count {
            if bytes[at] == quote {
                at += 1
                return String(decoding: out, as: UTF8.self)
            }
            at += 1
            try escape(into: &out)
            let from = at
            run()
            out.append(contentsOf: bytes[from..<at])
        }
        throw Broken()
    }

    private mutating func escape(into out: inout [UInt8]) throws(Broken) {
        guard at < bytes.count else { throw Broken() }
        let mark = bytes[at]
        at += 1
        switch mark {
        case quote, slash, UInt8(ascii: "/"): out.append(mark)
        case UInt8(ascii: "n"): out.append(0x0A)
        case UInt8(ascii: "t"): out.append(0x09)
        case UInt8(ascii: "r"): out.append(0x0D)
        case UInt8(ascii: "b"): out.append(0x08)
        case UInt8(ascii: "f"): out.append(0x0C)
        case UInt8(ascii: "u"): out.append(contentsOf: String(try scalar()).utf8)
        default: throw Broken()
        }
    }

    /// 그림 글자는 둘로 나뉘어 온다. 짝이 없는 반쪽은 알 수 없는 글자로 둔다.
    private mutating func scalar() throws(Broken) -> Unicode.Scalar {
        let first = try hex()
        guard (0xD800..<0xDC00).contains(first) else { return Unicode.Scalar(first) ?? "\u{FFFD}" }
        guard at + 1 < bytes.count, bytes[at] == slash, bytes[at + 1] == UInt8(ascii: "u") else { return "\u{FFFD}" }
        let back = at
        at += 2
        let second = try hex()
        guard (0xDC00..<0xE000).contains(second) else {
            at = back
            return "\u{FFFD}"
        }
        return Unicode.Scalar(0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)) ?? "\u{FFFD}"
    }

    private mutating func hex() throws(Broken) -> UInt32 {
        guard at + 4 <= bytes.count else { throw Broken() }
        var out: UInt32 = 0
        for _ in 0..<4 {
            let b = bytes[at]
            switch b {
            case 0x30...0x39: out = out << 4 | UInt32(b - 0x30)
            case 0x41...0x46: out = out << 4 | UInt32(b - 0x41 + 10)
            case 0x61...0x66: out = out << 4 | UInt32(b - 0x61 + 10)
            default: throw Broken()
            }
            at += 1
        }
        return out
    }

    // MARK: 숫자

    private static let powers: [Double] = [
        1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
    ]

    private mutating func number() throws(Broken) -> JSON {
        let start = at
        let minus = take("-")
        var digits: UInt64 = 0
        var (seen, below) = (0, 0)
        var (whole, exact) = (true, true)
        while at < bytes.count {
            let b = bytes[at]
            if b >= 0x30, b <= 0x39 {
                let (ten, over) = digits.multipliedReportingOverflow(by: 10)
                let (sum, more) = ten.addingReportingOverflow(UInt64(b - 0x30))
                if over || more { exact = false } else { digits = sum }
                seen += 1
                if !whole { below += 1 }
            } else if b == UInt8(ascii: "."), whole {
                whole = false
            } else if b == UInt8(ascii: "e") || b == UInt8(ascii: "E") {
                exact = false
                whole = false
                break
            } else {
                break
            }
            at += 1
        }
        guard seen > 0 else { throw Broken() }
        if whole, exact, digits <= UInt64(Int.max) { return .int(minus ? -Int(digits) : Int(digits)) }
        // 2^53 보다 작은 수를 10의 22승까지로 나누면 딱 맞는 값이 나온다. 시각이 모두 여기에 든다
        if exact, digits < 1 << 53, below < Self.powers.count {
            let value = Double(digits) / Self.powers[below]
            return .double(minus ? -value : value)
        }
        return try rare(from: start)
    }

    /// 아주 크거나 지수가 붙은 드문 수.
    private mutating func rare(from start: Int) throws(Broken) -> JSON {
        while at < bytes.count, "0123456789+-.eE".utf8.contains(bytes[at]) { at += 1 }
        guard let value = Double(text(start, at)), value.isFinite else { throw Broken() }
        return .double(value)
    }
}

// MARK: - 적기

extension JSON {
    public var data: Data { Data(bytes) }
    public var string: String { String(decoding: bytes, as: UTF8.self) }

    private var bytes: [UInt8] {
        var out: [UInt8] = []
        out.reserveCapacity(256)
        write(to: &out)
        return out
    }

    private func write(to out: inout [UInt8]) {
        switch self {
        case .null: out.append(contentsOf: "null".utf8)
        case .bool(let b): out.append(contentsOf: (b ? "true" : "false").utf8)
        case .int(let i): out.append(contentsOf: String(i).utf8)
        case .double(let d): out.append(contentsOf: (d.isFinite ? String(d) : "null").utf8)
        case .string(let s): Self.write(s, to: &out)
        case .array(let items):
            out.append(UInt8(ascii: "["))
            for (i, item) in items.enumerated() {
                if i > 0 { out.append(UInt8(ascii: ",")) }
                item.write(to: &out)
            }
            out.append(UInt8(ascii: "]"))
        case .object(let fields):
            out.append(UInt8(ascii: "{"))
            var first = true
            for (key, value) in fields {
                if !first { out.append(UInt8(ascii: ",")) }
                first = false
                Self.write(key, to: &out)
                out.append(UInt8(ascii: ":"))
                value.write(to: &out)
            }
            out.append(UInt8(ascii: "}"))
        }
    }

    private static func write(_ text: String, to out: inout [UInt8]) {
        out.append(quote)
        for b in text.utf8 {
            switch b {
            case quote, slash: out.append(contentsOf: [slash, b])
            case 0x0A: out.append(contentsOf: [slash, UInt8(ascii: "n")])
            case 0x0D: out.append(contentsOf: [slash, UInt8(ascii: "r")])
            case 0x09: out.append(contentsOf: [slash, UInt8(ascii: "t")])
            case 0..<0x20: out.append(contentsOf: "\\u00\(b < 0x10 ? "0" : "")\(String(b, radix: 16))".utf8)
            default: out.append(b)
            }
        }
        out.append(quote)
    }
}
