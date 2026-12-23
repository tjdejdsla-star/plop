import CommonCrypto
import CryptoKit
import Foundation

/// 폰에서 보는 Mac 화면에 쓰는 것들의 묶음.
nonisolated enum Far {}

nonisolated extension Far {
    /// Mac 화면 공유에 이름과 암호를 대는 셈. 암호는 이 자리에서 잠가 나가고 plop 은 보지 못한다.
    enum Lock {
        /// 이름과 암호 방식(30): 둘만 아는 값을 디피-헬먼으로 만들고, 그것으로 이름과 암호를 잠근다.
        /// `mine` 은 시험에서만 준다.
        static func seal(generator: [UInt8], prime: [UInt8], theirs: [UInt8], user: String, password: String, mine: [UInt8]? = nil) -> [UInt8]? {
            guard let field = Field(prime) else { return nil }
            var secret = mine ?? random(prime.count)
            // 0 이 되지 않고 법보다 크지 않게
            if mine == nil { (secret[0], secret[secret.count - 1]) = (secret[0] & 0x7F, secret[secret.count - 1] | 1) }
            var letter = random(128)
            for (at, word) in [(0, user), (64, password)] {
                let bytes = Array(word.utf8.prefix(63)) + [0]
                letter.replaceSubrange(at..<at + bytes.count, with: bytes)
            }
            let key = Array(Insecure.MD5.hash(data: field.power(theirs, secret)))
            return crypt(letter, key, CCAlgorithm(kCCAlgorithmAES)).map { $0 + field.power(generator, secret) }
        }

        /// 암호만 묻는 방식(2): 받은 16바이트를 암호 앞 여덟 글자로 잠근다. 비트를 거꾸로 읽는 것이 약속이다.
        static func answer(_ question: [UInt8], password: String) -> [UInt8]? {
            var key = [UInt8](repeating: 0, count: 8)
            for (at, letter) in password.utf8.prefix(8).enumerated() {
                key[at] = (0..<8).reduce(0) { $0 | (letter >> $1 & 1) << (7 - $1) }
            }
            return crypt(question, key, CCAlgorithm(kCCAlgorithmDES))
        }

        private static func random(_ count: Int) -> [UInt8] {
            var dice = SystemRandomNumberGenerator()
            return (0..<count).map { _ in .random(in: .min ... .max, using: &dice) }
        }

        private static func crypt(_ plain: [UInt8], _ key: [UInt8], _ way: CCAlgorithm) -> [UInt8]? {
            var out = [UInt8](repeating: 0, count: plain.count + 16)
            var count = 0
            let done = CCCrypt(CCOperation(kCCEncrypt), way, CCOptions(kCCOptionECBMode), key, key.count, nil, plain, plain.count, &out, out.count, &count)
            return done == kCCSuccess ? Array(out.prefix(count)) : nil
        }
    }

    /// 큰 홀수를 법으로 하는 거듭제곱. 나누지 않고 곱하기만으로 줄인다(몽고메리).
    struct Field {
        private let size: Int
        private let prime: [UInt64]
        /// 가장 낮은 칸의 역수(부호를 바꾼 것)
        private let inverse: UInt64
        /// 곱하는 꼴로 옮겨 주는 값(R²)
        private let lift: [UInt64]

        init?(_ bytes: [UInt8]) {
            size = bytes.count
            prime = Self.limbs(bytes, (bytes.count + 7) / 8)
            guard let low = prime.first, low & 1 == 1, bytes.contains(where: { $0 > 1 }) else { return nil }
            inverse = 0 &- (0..<6).reduce(UInt64(1)) { guess, _ in guess &* (2 &- low &* guess) }
            var one = [UInt64](repeating: 0, count: prime.count)
            one[0] = 1
            for _ in 0..<(128 * prime.count) { one = Self.double(one, prime) }
            lift = one
        }

        func power(_ base: [UInt8], _ exponent: [UInt8]) -> [UInt8] {
            var one = [UInt64](repeating: 0, count: prime.count)
            one[0] = 1
            let step = times(Self.limbs(base, prime.count), lift)
            var result = times(one, lift)
            for byte in exponent {
                for bit in (0..<8).reversed() {
                    result = times(result, result)
                    if byte >> bit & 1 == 1 { result = times(result, step) }
                }
            }
            let last = times(result, one)
            return (0..<size).reversed().map { UInt8(truncatingIfNeeded: last[$0 / 8] >> (UInt64($0 % 8) * 8)) }
        }

        private static func limbs(_ bytes: [UInt8], _ count: Int) -> [UInt64] {
            var out = [UInt64](repeating: 0, count: count)
            for (at, byte) in bytes.reversed().enumerated() where at / 8 < count { out[at / 8] |= UInt64(byte) << (UInt64(at % 8) * 8) }
            return out
        }

        private static func fits(_ a: [UInt64], under b: [UInt64]) -> Bool {
            for i in a.indices.reversed() where a[i] != b[i] { return a[i] < b[i] }
            return false
        }

        private static func minus(_ a: [UInt64], _ b: [UInt64]) -> [UInt64] {
            var (out, borrow) = (a, false)
            for i in a.indices {
                let (x, first) = a[i].subtractingReportingOverflow(b[i])
                let (y, second) = x.subtractingReportingOverflow(borrow ? 1 : 0)
                (out[i], borrow) = (y, first || second)
            }
            return out
        }

        private static func double(_ a: [UInt64], _ prime: [UInt64]) -> [UInt64] {
            var (out, carry) = (a, UInt64(0))
            for i in a.indices { (out[i], carry) = (a[i] << 1 | carry, a[i] >> 63) }
            return carry != 0 || !fits(out, under: prime) ? minus(out, prime) : out
        }

        /// a·b/R. 한 칸씩 곱하며 낮은 칸을 0 으로 만들어 버린다.
        private func times(_ a: [UInt64], _ b: [UInt64]) -> [UInt64] {
            let count = prime.count
            var sum = [UInt64](repeating: 0, count: count + 2)
            for i in 0..<count {
                Self.add(&sum, a, b[i])
                Self.add(&sum, prime, sum[0] &* inverse)
                for j in 0...count { sum[j] = sum[j + 1] }
                sum[count + 1] = 0
            }
            let out = Array(sum.prefix(count))
            return sum[count] != 0 || !Self.fits(out, under: prime) ? Self.minus(out, prime) : out
        }

        private static func add(_ sum: inout [UInt64], _ a: [UInt64], _ by: UInt64) {
            var carry: UInt64 = 0
            for j in a.indices {
                var (high, low) = a[j].multipliedFullWidth(by: by)
                var over: Bool
                (low, over) = low.addingReportingOverflow(carry)
                if over { high += 1 }
                (sum[j], over) = sum[j].addingReportingOverflow(low)
                carry = high + (over ? 1 : 0)
            }
            let over: Bool
            (sum[a.count], over) = sum[a.count].addingReportingOverflow(carry)
            if over { sum[a.count + 1] += 1 }
        }
    }
}
