import CryptoKit
import Foundation

/// 폰과 컴퓨터만 아는 열쇠로 잠그는 부분. Noise_IK_25519_ChaChaPoly_SHA256 을 그대로 따른다.
///
/// 폰은 QR 로 컴퓨터의 공개 열쇠를 미리 안다. 첫 말에 제 열쇠를 잠가 보내고, 답이 풀리면 그 컴퓨터가 맞다.
/// 연결마다 새 열쇠를 쓰므로 나중에 열쇠가 새어도 지난 대화는 풀리지 않는다.
enum Noise {
    typealias Private = Curve25519.KeyAgreement.PrivateKey
    typealias Public = Curve25519.KeyAgreement.PublicKey

    /// 잠금이 맞지 않는다. 그 줄은 끊어야 한다.
    struct Broken: Error {}

    /// 한 통의 가장 큰 크기와, 통마다 붙는 확인표의 크기.
    static let limit = 65_535, tag = 16

    /// 겉에 보여도 되는 번호를 만들 때 쓴다.
    static func digest(_ label: String, _ data: Data) -> Data {
        var sum = SHA256()
        sum.update(data: Data(label.utf8))
        sum.update(data: data)
        return Data(sum.finalize())
    }

    /// 컴퓨터가 이 폰을 부르는 번호.
    static func device(_ key: Public) -> String {
        String(digest("plop-device/1", key.rawRepresentation).base64URL.prefix(12))
    }
}

/// 한 방향의 잠금. 몇 번째 글인지가 번호에 들어가서 보낸 차례대로만 풀린다.
/// 같은 번호를 두 번 쓰면 잠금이 무너지므로 베낄 수 없게 둔다.
struct Lock: ~Copyable, Sendable {
    private let key: SymmetricKey
    private var count: UInt64 = 0

    init(_ key: SymmetricKey) { self.key = key }

    private func nonce() throws -> ChaChaPoly.Nonce {
        guard count < .max else { throw Noise.Broken() }
        var raw = Data(count: 4)
        withUnsafeBytes(of: count.littleEndian) { raw.append(contentsOf: $0) }
        return try ChaChaPoly.Nonce(data: raw)
    }

    /// 잠근 글과 확인표. 번호는 양쪽이 세고 있어 보내지 않는다.
    mutating func seal(_ plain: Data, with mark: Data = Data()) throws -> Data {
        guard plain.count <= Noise.limit - Noise.tag else { throw Noise.Broken() }
        let box = try ChaChaPoly.seal(plain, using: key, nonce: nonce(), authenticating: mark)
        count += 1
        return box.combined.dropFirst(12)
    }

    mutating func open(_ sealed: Data, with mark: Data = Data()) throws -> Data {
        guard sealed.count >= Noise.tag else { throw Noise.Broken() }
        let box = try ChaChaPoly.SealedBox(nonce: nonce(), ciphertext: sealed.dropLast(Noise.tag), tag: sealed.suffix(Noise.tag))
        guard let plain = try? ChaChaPoly.open(box, using: key, authenticating: mark) else { throw Noise.Broken() }
        count += 1
        return plain
    }
}

/// 악수하는 동안 양쪽이 똑같이 섞어 가는 값.
struct Mix: ~Copyable {
    private(set) var hash: Data
    private var chain: SymmetricKey
    private var lock: Lock

    init(home: Noise.Public) {
        let name = Data("Noise_IK_25519_ChaChaPoly_SHA256".utf8)  // 꼭 32바이트라 그대로 첫 값이 된다
        hash = name
        chain = SymmetricKey(data: name)
        lock = Lock(SymmetricKey(size: .bits256))
        stir(Data("plop-link/1".utf8))
        stir(home.rawRepresentation)
    }

    mutating func stir(_ data: Data) {
        var sum = SHA256()
        sum.update(data: hash)
        sum.update(data: data)
        hash = Data(sum.finalize())
    }

    /// 두 열쇠가 만나 생긴 값을 섞는다. 약한 열쇠(늘 같은 값이 나오는 것)는 CryptoKit 이 거절한다.
    mutating func meet(_ mine: Noise.Private, _ theirs: Noise.Public) throws {
        guard let shared = try? mine.sharedSecretFromKeyAgreement(with: theirs) else { throw Noise.Broken() }
        let both = shared.hkdfDerivedSymmetricKey(using: SHA256.self, salt: chain.bytes, sharedInfo: Data(), outputByteCount: 64)
        let (first, second) = both.halves
        chain = first
        lock = Lock(second)
    }

    mutating func seal(_ plain: Data) throws -> Data {
        let sealed = try lock.seal(plain, with: hash)
        stir(sealed)
        return sealed
    }

    mutating func open(_ sealed: Data) throws -> Data {
        let plain = try lock.open(sealed, with: hash)
        stir(sealed)
        return plain
    }

    /// (폰이 보내는 쪽, 컴퓨터가 보내는 쪽)
    func split() -> (SymmetricKey, SymmetricKey) {
        HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: Data()), salt: chain.bytes, info: Data(), outputByteCount: 64).halves
    }
}

/// 폰이 거는 악수. 한 번 쓰고 버린다.
struct Handshake: ~Copyable {
    /// 악수가 끝난 뒤.
    struct Joined {
        /// 컴퓨터가 한 말
        let said: Data
        let hash: Data
        /// 보낼 때와 받을 때의 열쇠. 저마다 Lock 하나를 만들고 버린다
        let tx: SymmetricKey
        let rx: SymmetricKey
    }

    private let me: Noise.Private
    private let once: Noise.Private
    private let home: Noise.Public
    private var mix: Mix

    /// once 는 이번에만 쓰는 열쇠다. 시험에서만 정해 준다.
    init(me: Noise.Private, home: Noise.Public, once: Noise.Private = Noise.Private()) {
        self.me = me
        self.once = once
        self.home = home
        mix = Mix(home: home)
    }

    /// 첫 말: 이번에만 쓸 열쇠, 잠근 내 열쇠, 잠근 글.
    mutating func hello(_ say: Data) throws -> Data {
        var out = once.publicKey.rawRepresentation
        mix.stir(out)
        try mix.meet(once, home)
        out += try mix.seal(me.publicKey.rawRepresentation)
        try mix.meet(me, home)
        out += try mix.seal(say)
        guard out.count <= Noise.limit else { throw Noise.Broken() }
        return out
    }

    /// 컴퓨터의 답을 푼다. 풀리면 QR 의 그 컴퓨터가 맞다.
    consuming func join(_ answer: Data) throws -> Joined {
        guard answer.count >= 32 + Noise.tag else { throw Noise.Broken() }
        let theirs = Data(answer.prefix(32))
        mix.stir(theirs)
        let key = try Noise.Public(rawRepresentation: theirs)
        try mix.meet(once, key)
        try mix.meet(me, key)
        let said = try mix.open(Data(answer.dropFirst(32)))
        let (tx, rx) = mix.split()
        return Joined(said: said, hash: mix.hash, tx: tx, rx: rx)
    }
}

extension SymmetricKey {
    fileprivate var bytes: Data { withUnsafeBytes { Data($0) } }

    fileprivate var halves: (SymmetricKey, SymmetricKey) {
        withUnsafeBytes { (SymmetricKey(data: $0[..<32]), SymmetricKey(data: $0[32...])) }
    }
}

// 주소에 넣어도 되는 글자로 적은 바이트(base64url, 끝의 = 없이).
extension Data {
    var base64URL: String {
        base64EncodedString().replacing("+", with: "-").replacing("/", with: "_").replacing("=", with: "")
    }

    init?(base64URL text: some StringProtocol) {
        let plain = String(text).replacing("-", with: "+").replacing("_", with: "/")
        self.init(base64Encoded: plain + String(repeating: "=", count: (4 - plain.count % 4) % 4))
    }
}
