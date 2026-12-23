import Foundation
import PlopData

/// 같은 Wi-Fi 에서 두드려 볼 주소 하나. 집 안 주소와 Tailscale 주소만 받는다.
/// 127.0.0.1 은 시뮬레이터가 제 컴퓨터를 부를 때 쓴다.
struct Spot: Sendable, Hashable, Codable, CustomStringConvertible {
    let ip: [UInt8]
    let port: UInt16

    init?(_ text: some StringProtocol) {
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        guard parts.count == 2, let port = UInt16(parts[1]), port > 0 else { return nil }
        let ip = parts[0].split(separator: ".", omittingEmptySubsequences: false).compactMap { s in
            UInt8(s).flatMap { String($0) == s ? $0 : nil }
        }
        self.init(ip: ip, port: port)
    }

    init?(ip: [UInt8], port: UInt16) {
        guard ip.count == 4 else { return nil }
        (self.ip, self.port) = (ip, port)
        let home = ip[0] == 10 || ip[0] == 192 && ip[1] == 168 || ip[0] == 172 && 16...31 ~= ip[1] || ip[0] == 127
        guard home || tailscale else { return nil }
    }

    var tailscale: Bool { ip[0] == 100 && 64...127 ~= ip[1] }
    var way: Way { tailscale ? .tailscale : .wifi }
    var description: String { ip.map(String.init).joined(separator: ".") + ":\(port)" }
    var url: URL? { URL(string: "ws://\(self)/v1/direct") }

    init(from decoder: any Decoder) throws {
        let c = try decoder.singleValueContainer()
        guard let spot = Spot(try c.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: c, debugDescription: "address")
        }
        self = spot
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }

    /// 여러 주소 가운데 쓸 수 있는 것만, 겹치지 않게.
    static func all(_ texts: [some StringProtocol], most: Int = 6) -> [Spot] {
        var out: [Spot] = []
        for spot in texts.compactMap({ Spot($0) }) where !out.contains(spot) { out.append(spot) }
        return Array(out.prefix(most))
    }
}

/// 중계의 주소. https 만 받고, 집 안에서 제 중계를 돌리는 사람을 위해 집 안 주소에만 http 를 둔다.
struct Relay: Sendable, Hashable, Codable {
    let url: URL

    init?(_ text: String) {
        guard text.utf8.count <= 200, let parts = URLComponents(string: text), let host = parts.host, !host.isEmpty,
            parts.user == nil, parts.password == nil, parts.query == nil, parts.fragment == nil
        else { return nil }
        let near = Spot(host + ":1") != nil || host == "localhost" || host.hasSuffix(".local")
        guard parts.scheme == "https" || parts.scheme == "http" && near else { return nil }
        guard let url = URL(string: String(text.reversed().drop { $0 == "/" }.reversed())) else { return nil }
        self.url = url
    }

    /// 폰이 붙는 자리.
    func seat(_ room: String) -> URL? {
        URL(string: "ws" + url.absoluteString.dropFirst(4) + "/v1/client/" + room)
    }

    func desk(_ work: String) -> URL { url.appending(path: "v1/push/" + work) }

    init(from decoder: any Decoder) throws {
        let c = try decoder.singleValueContainer()
        guard let relay = Relay(try c.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: c, debugDescription: "relay")
        }
        self = relay
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(url.absoluteString)
    }
}

/// 폰이 불러도 되는 주소인지는 컴퓨터가 정한다. 여기서는 어떤 경우에도 부르면 안 되는 것만 막는다.
enum Gate {
    static func check(_ call: Call) throws {
        guard allows(call.path) else { throw Fault.refused(status: 403, say: String(localized: "이 주소는 컴퓨터 안에서만 쓸 수 있어요.")) }
        guard (call.body?.count ?? 0) <= biggest else {
            throw Fault.refused(status: 413, say: String(localized: "한 번에 100MB 까지만 보낼 수 있어요."))
        }
    }

    /// 컴퓨터가 요청 하나에 받는 몸의 크기.
    static let biggest = 100 << 20

    /// 컴퓨터는 %XX 를 풀고 겹친 빗금을 떼어 읽는다. 같은 눈으로 본다.
    static func allows(_ path: String) -> Bool {
        guard path.hasPrefix("/"), !path.hasPrefix("//"), path.utf8.count <= 16_000 else { return false }
        guard path.utf8.allSatisfy({ $0 > 0x20 && $0 != 0x7F }), !path.contains("#") else { return false }
        guard let plain = path.prefix(while: { $0 != "?" }).removingPercentEncoding else { return false }
        guard !plain.contains("\\"), plain.unicodeScalars.allSatisfy({ $0.value >= 0x20 && $0.value != 0x7F }) else { return false }
        let parts = plain.split(separator: "/")
        return parts.first?.lowercased() != "internal" && !parts.contains { $0 == ".." || $0 == "." }
    }
}

extension String {
    /// 밖에서 온 이름을 화면에 보일 수 있게. 보이지 않는 글자를 떼고 길이를 줄인다.
    func tidy(_ most: Int = 60) -> String {
        let seen = unicodeScalars.filter { s in
            switch s.properties.generalCategory {
            case .control, .format, .lineSeparator, .paragraphSeparator, .surrogate, .privateUse, .unassigned: s == "\u{200D}"
            default: true
            }
        }
        return String(String(String.UnicodeScalarView(seen)).trimmingCharacters(in: .whitespacesAndNewlines).prefix(most))
    }
}
