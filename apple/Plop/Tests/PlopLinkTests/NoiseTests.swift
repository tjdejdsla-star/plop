import CryptoKit
import Foundation
import Testing
@testable import PlopLink

/// 컴퓨터 쪽과 함께 쓰는 시험 값(link/tests/vectors.json). 바이트 하나까지 같아야 이미 나간 판과 이어진다.
private struct Vectors: Decodable {
    struct Message: Decodable {
        let dir: String
        let n: Int
        let plain_hex: String
        let cipher_hex: String
    }
    struct Room: Decodable {
        let host_token_hex: String
        let room: String
    }
    struct Note: Decodable {
        let key_hex: String
        let sealed: String
        let title: String
    }
    let mac_static_priv, mac_static_pub, mac_ephemeral_priv: String
    let phone_static_priv, phone_static_pub, phone_ephemeral_priv: String
    let payload1_hex, payload2_hex, msg1_hex, msg2_hex, handshake_hash: String
    let transport: [Message]
    let room: Room
    let note: Note

    static func load() throws -> Vectors {
        let root = (0..<5).reduce(URL(filePath: #filePath)) { url, _ in url.deletingLastPathComponent() }
        return try JSONDecoder().decode(Vectors.self, from: Data(contentsOf: root.appending(path: "link/tests/vectors.json")))
    }
}

private func bytes(_ hex: String) -> Data {
    let all = Array(hex)
    return Data(stride(from: 0, to: all.count, by: 2).compactMap { UInt8(String(all[$0...($0 + 1)]), radix: 16) })
}

private func secret(_ hex: String) throws -> Noise.Private { try Noise.Private(rawRepresentation: bytes(hex)) }

@Suite struct NoiseTests {
    @Test func a_handshake_matches_the_shared_vectors() throws {
        let v = try Vectors.load()
        let home = try Noise.Public(rawRepresentation: bytes(v.mac_static_pub))
        #expect(try secret(v.phone_static_priv).publicKey.rawRepresentation == bytes(v.phone_static_pub))
        var shake = Handshake(me: try secret(v.phone_static_priv), home: home, once: try secret(v.phone_ephemeral_priv))
        #expect(try shake.hello(bytes(v.payload1_hex)) == bytes(v.msg1_hex))
        let joined = try shake.join(bytes(v.msg2_hex))
        #expect(joined.said == bytes(v.payload2_hex))
        #expect(joined.hash == bytes(v.handshake_hash))
    }

    @Test func messages_match_the_shared_vectors_in_both_directions() throws {
        let v = try Vectors.load()
        var shake = Handshake(
            me: try secret(v.phone_static_priv), home: try Noise.Public(rawRepresentation: bytes(v.mac_static_pub)),
            once: try secret(v.phone_ephemeral_priv))
        _ = try shake.hello(bytes(v.payload1_hex))
        let joined = try shake.join(bytes(v.msg2_hex))
        var tx = Lock(joined.tx)
        var rx = Lock(joined.rx)
        for message in v.transport {
            if message.dir == "phone->mac" {
                #expect(try tx.seal(bytes(message.plain_hex)) == bytes(message.cipher_hex))
            } else {
                #expect(try rx.open(bytes(message.cipher_hex)) == bytes(message.plain_hex))
            }
        }
    }

    @Test func the_computers_half_used_by_these_tests_matches_the_vectors_too() throws {
        let v = try Vectors.load()
        let (me, once) = (try secret(v.mac_static_priv), try secret(v.mac_ephemeral_priv))
        let first = bytes(v.msg1_hex)
        var mix = Mix(home: me.publicKey)
        mix.stir(Data(first.prefix(32)))
        let phoneOnce = try Noise.Public(rawRepresentation: first.prefix(32))
        try mix.meet(me, phoneOnce)
        let phone = try Noise.Public(rawRepresentation: mix.open(Data(first.dropFirst(32).prefix(48))))
        #expect(phone.rawRepresentation == bytes(v.phone_static_pub))
        try mix.meet(me, phone)
        #expect(try mix.open(Data(first.dropFirst(80))) == bytes(v.payload1_hex))
        var out = once.publicKey.rawRepresentation
        mix.stir(out)
        try mix.meet(once, phoneOnce)
        try mix.meet(once, phone)
        out += try mix.seal(bytes(v.payload2_hex))
        #expect(out == bytes(v.msg2_hex))
        #expect(mix.hash == bytes(v.handshake_hash))
        #expect(FakeRelay.room(bytes(v.room.host_token_hex)) == v.room.room)
    }

    @Test func a_changed_or_repeated_or_reordered_message_does_not_open() throws {
        let v = try Vectors.load()
        let key = SymmetricKey(data: bytes(v.note.key_hex))
        var seal = Lock(key)
        var open = Lock(key)
        let boxes = try ["하나", "둘", "셋"].map { try seal.seal(Data($0.utf8)) }
        for i in boxes[0].indices {
            var bad = boxes[0]
            bad[i] ^= 1
            #expect(throws: Noise.Broken.self) { try open.open(bad) }
        }
        #expect(throws: Noise.Broken.self) { try open.open(boxes[1]) }
        #expect(try open.open(boxes[0]) == Data("하나".utf8))
        #expect(throws: Noise.Broken.self) { try open.open(boxes[0]) }
        #expect(throws: Noise.Broken.self) { try open.open(Data()) }
        #expect(try open.open(boxes[1]) == Data("둘".utf8))
    }

    @Test func an_answer_from_another_computer_does_not_open() throws {
        let v = try Vectors.load()
        let other = Noise.Private().publicKey
        var shake = Handshake(me: try secret(v.phone_static_priv), home: other, once: try secret(v.phone_ephemeral_priv))
        _ = try shake.hello(Data("{}".utf8))
        do {
            _ = try shake.join(bytes(v.msg2_hex))
            Issue.record("다른 컴퓨터의 답이 풀렸다")
        } catch {}
    }

    @Test func a_weak_key_is_refused() throws {
        // 어떤 열쇠와 만나도 0 이 나오는 점
        let weak = try Noise.Public(rawRepresentation: Data(count: 32))
        var shake = Handshake(me: Noise.Private(), home: weak)
        #expect(throws: Noise.Broken.self) { try shake.hello(Data()) }
    }

    @Test func a_sealed_note_from_the_vectors_opens() throws {
        let v = try Vectors.load()
        let sealed = try #require(Data(base64URL: v.note.sealed))
        #expect(Sealed.open(sealed, bytes(v.note.key_hex))?.title == v.note.title)
        #expect(Sealed.open(sealed, Data(count: 32)) == nil)
    }
}
