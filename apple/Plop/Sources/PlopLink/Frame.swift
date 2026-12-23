import Foundation
import PlopData

/// 잠긴 길 안에서 오가는 한마디(link/docs/PROTOCOL.md 4장). 첫 바이트가 무엇인지 말해 준다.
enum Frame {
    /// 몸은 이만큼씩 나눠 보낸다. 중계가 한 번에 받는 크기(70,000)보다 작다.
    static let most = 60_000

    private static let word: UInt8 = 1, piece: UInt8 = 2

    static func say(_ say: Say) throws -> Data {
        try Data([word]) + JSONEncoder().encode(say)
    }

    static func piece(_ id: UInt32, _ body: Data) -> Data {
        var out = Data(capacity: 5 + body.count)
        out.append(piece)
        withUnsafeBytes(of: id.bigEndian) { out.append(contentsOf: $0) }
        out.append(body)
        return out
    }

    /// 컴퓨터가 한 말.
    enum Heard: Equatable {
        case told(Told)
        case piece(UInt32, Data)
        /// 모르는 꼴. 새 컴퓨터가 더 보낼 수 있어 넘어간다
        case other
    }

    /// JSON 이라고 해 놓고 아니면 던진다. 그 줄은 끊는다.
    static func read(_ plain: Data) throws -> Heard {
        let rest = plain.dropFirst()
        switch plain.first {
        case word: return .told(try JSONDecoder().decode(Told.self, from: rest))
        case piece where rest.count >= 4:
            return .piece(rest.prefix(4).reduce(0) { $0 << 8 | UInt32($1) }, Data(rest.dropFirst(4)))
        default: return .other
        }
    }
}

/// 폰이 하는 말. 쓰지 않는 칸은 보내지 않는다.
struct Say: Encodable {
    var t: String
    var id: UInt32?
    var m: String?
    var p: String?
    var h: [String: String]?
    var len: Int?
    var push_id: String?
    var key: String?
    var url: String?

    static func ask(_ id: UInt32, _ call: Call) -> Say {
        var headers = Dictionary(call.headers.map { ($0.lowercased(), $1) }) { $1 }
        if call.body != nil, headers["content-type"] == nil { headers["content-type"] = "application/json" }
        return Say(t: "req", id: id, m: call.method.rawValue, p: call.path, h: headers, len: call.body?.count ?? 0)
    }

    static func cancel(_ id: UInt32) -> Say { Say(t: "cancel", id: id) }
    static let ping = Say(t: "ping")
    static let bye = Say(t: "bye")
}

/// 컴퓨터가 한 말. 모양이 다른 칸은 비워 둔다.
struct Told: Decodable, Equatable {
    var t: String
    var id: UInt32?
    var status: Int?
    var headers: [String: String]
    var msg: String?
    var why: String?

    private enum Key: String, CodingKey { case t, id, s, h, msg, why }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        t = (try? c.decode(String.self, forKey: .t)) ?? ""
        id = try? c.decode(UInt32.self, forKey: .id)
        status = try? c.decode(Int.self, forKey: .s)
        headers = (try? c.decode([String: String].self, forKey: .h)) ?? [:]
        msg = try? c.decode(String.self, forKey: .msg)
        why = try? c.decode(String.self, forKey: .why)
    }
}

/// 첫 인사. 폰이 누구인지 알리고, 처음 한 번은 짝 표를 함께 낸다.
struct Greeting: Encodable {
    var v = 1
    var name: String
    var kind: String
    var app: String
    var lang: String
    var pair: String?
}

/// 첫 인사에 컴퓨터가 한 답.
struct Hello: Decodable, Sendable, Hashable {
    var v: Int
    var ok: Bool
    var why: String?
    var mac: String
    var family: String?
    var via: String
    var lan: [String]
    var push: Bool
    var relay: String?

    private enum Key: String, CodingKey { case v, ok, why, mac, mac_family, via, lan, push, relay }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        v = (try? c.decode(Int.self, forKey: .v)) ?? 0
        ok = (try? c.decode(Bool.self, forKey: .ok)) ?? false
        why = try? c.decode(String.self, forKey: .why)
        mac = (try? c.decode(String.self, forKey: .mac)) ?? ""
        family = try? c.decode(String.self, forKey: .mac_family)
        via = (try? c.decode(String.self, forKey: .via)) ?? ""
        lan = (try? c.decode([String].self, forKey: .lan)) ?? []
        push = (try? c.decode(Bool.self, forKey: .push)) ?? false
        relay = try? c.decode(String.self, forKey: .relay)
    }
}
