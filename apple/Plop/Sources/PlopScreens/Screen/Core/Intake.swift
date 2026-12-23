import Foundation
import zlib

nonisolated extension Far {
    /// 화면을 그릴 수 없게 된 까닭.
    enum Trouble: Error, Equatable {
        /// 이름이나 암호가 다르다.
        case wrongPassword
        /// 거듭 틀려 Mac 이 잠시 막았다.
        case lockedOut
        /// 줄이 끊겼다.
        case cut
        /// 알아듣지 못하는 말이다. 까닭은 보고에만 쓴다.
        case strange(String)
    }

    /// 조각조각 오는 것을 필요한 만큼씩 떼어 읽는다.
    final class Intake {
        private var got: [UInt8] = []
        private var at = 0
        private var chunks: AsyncThrowingStream<Data, any Error>.Iterator

        init(_ chunks: AsyncThrowingStream<Data, any Error>) { self.chunks = chunks.makeAsyncIterator() }

        private func need(_ count: Int) async throws {
            if got.count - at >= count { return }
            got.removeFirst(at)
            at = 0
            got.reserveCapacity(count)
            while got.count < count {
                var from = chunks
                let more = try await from.next(isolation: #isolation)
                chunks = from
                guard let more else { throw Trouble.cut }
                got += more
            }
        }

        func bytes(_ count: Int) async throws -> [UInt8] {
            guard count >= 0, count <= 1 << 28 else { throw Trouble.strange("길이 \(count)") }
            try await need(count)
            defer { at += count }
            return Array(got[at..<at + count])
        }

        func byte() async throws -> Int {
            try await need(1)
            defer { at += 1 }
            return Int(got[at])
        }

        func pair() async throws -> Int {
            try await need(2)
            defer { at += 2 }
            return Int(got[at]) << 8 | Int(got[at + 1])
        }

        func four() async throws -> UInt32 {
            try await need(4)
            defer { at += 4 }
            return got[at..<at + 4].reduce(0) { $0 << 8 | UInt32($1) }
        }

        func skip(_ count: Int) async throws { _ = try await bytes(count) }
    }

    /// 눌러 담은 것을 푼다. 한 줄기로 이어지는 것이라 화면이 끝날 때까지 같은 것을 쓴다.
    final class Puff {
        private var stream = z_stream()
        private var isReady = false

        init() { isReady = inflateInit_(&stream, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK }
        deinit { if isReady { inflateEnd(&stream) } }

        func reset() { if isReady { inflateReset(&stream) } }

        /// 받은 덩이를 끝까지 푼다. `most` 보다 많이 나오면 잘못된 것이다.
        func open(_ packed: [UInt8], most: Int) throws -> [UInt8] {
            guard isReady else { throw Trouble.strange("풀 수 없음") }
            var out = [UInt8](repeating: 0, count: most + 64)
            var made = 0
            try packed.withUnsafeBufferPointer { from in
                stream.next_in = UnsafeMutablePointer(mutating: from.baseAddress)
                stream.avail_in = uInt(from.count)
                while stream.avail_in > 0 {
                    let room = out.count - made
                    guard room > 0 else { throw Trouble.strange("너무 많이 나옴") }
                    let said = out.withUnsafeMutableBufferPointer { to in
                        stream.next_out = to.baseAddress! + made
                        stream.avail_out = uInt(room)
                        return inflate(&stream, Z_SYNC_FLUSH)
                    }
                    made = out.count - Int(stream.avail_out)
                    if said == Z_STREAM_END || said == Z_BUF_ERROR { break }
                    guard said == Z_OK else { throw Trouble.strange("풀다가 \(said)") }
                }
            }
            (stream.next_in, stream.next_out) = (nil, nil)
            guard made <= most else { throw Trouble.strange("너무 많이 나옴") }
            out.removeLast(out.count - made)
            return out
        }
    }

    /// 풀어 낸 것을 앞에서부터 읽는다.
    struct Strip {
        private let bytes: [UInt8]
        private var at = 0

        init(_ bytes: [UInt8]) { self.bytes = bytes }

        mutating func byte() throws -> Int {
            guard at < bytes.count else { throw Trouble.strange("모자람") }
            defer { at += 1 }
            return Int(bytes[at])
        }

        /// 세 바이트짜리 점 하나(파랑, 초록, 빨강).
        mutating func dot() throws -> UInt32 {
            guard at + 3 <= bytes.count else { throw Trouble.strange("모자람") }
            defer { at += 3 }
            return Dot.make(red: bytes[at + 2], green: bytes[at + 1], blue: bytes[at])
        }

        /// 같은 것이 몇 번 이어지나: 255 가 아닌 것이 나올 때까지 더한다.
        mutating func run() throws -> Int {
            var (sum, last) = (1, 255)
            while last == 255 {
                last = try byte()
                sum += last
            }
            return sum
        }
    }

    enum Dot {
        static func make(red: UInt8, green: UInt8, blue: UInt8) -> UInt32 { 0xFF00_0000 | UInt32(red) << 16 | UInt32(green) << 8 | UInt32(blue) }
        /// 네 바이트로 온 점들(파랑, 초록, 빨강, 빈칸).
        static func many(_ bytes: [UInt8]) -> [UInt32] {
            [UInt32](unsafeUninitializedCapacity: bytes.count / 4) { out, count in
                bytes.withUnsafeBytes { from in
                    for i in 0..<bytes.count / 4 { out[i] = UInt32(littleEndian: from.loadUnaligned(fromByteOffset: i * 4, as: UInt32.self)) | 0xFF00_0000 }
                }
                count = bytes.count / 4
            }
        }
    }
}
