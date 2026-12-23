import CoreGraphics
import Foundation
import ImageIO

nonisolated extension Far {
    /// 온 네모를 풀어 그림판에 그린다. 방식마다 규약(RFC 6143 과 Tight)이 정한 꼴이 다르다.
    final class Brush {
        enum Way: Int32 {
            case raw = 0, copy = 1, hextile = 5, zlib = 6, tight = 7, zrle = 16
        }

        let board: Board
        private let intake: Intake
        private let whole = Puff()
        private let tiled = Puff()
        private let four = [Puff(), Puff(), Puff(), Puff()]

        init(_ board: Board, _ intake: Intake) {
            self.board = board
            self.intake = intake
        }

        func draw(_ way: Way, _ box: Box) async throws {
            guard box.inside(board.width, board.height) else { throw Trouble.strange("화면 밖 \(box)") }
            switch way {
            case .raw: try board.put(box, Dot.many(await intake.bytes(box.width * box.height * 4)))
            case .copy:
                let (x, y) = (try await intake.pair(), try await intake.pair())
                try board.move(box, from: x, y)
            case .hextile: try await hextile(box)
            case .zlib:
                let packed = try await intake.bytes(Int(intake.four()))
                try board.put(box, Dot.many(whole.open(packed, most: box.width * box.height * 4)))
            case .tight: try await tight(box)
            case .zrle:
                let packed = try await intake.bytes(Int(intake.four()))
                try zrle(box, packed)
            }
        }

        private func tiles(_ box: Box, _ side: Int, _ each: (Box) throws -> Void) rethrows {
            for y in stride(from: box.y, to: box.y + box.height, by: side) {
                for x in stride(from: box.x, to: box.x + box.width, by: side) {
                    try each(Box(x: x, y: y, width: min(side, box.x + box.width - x), height: min(side, box.y + box.height - y)))
                }
            }
        }

        // MARK: Hextile

        private func hextile(_ box: Box) async throws {
            var parts: [Box] = []
            tiles(box, 16) { parts.append($0) }
            var (back, front) = (UInt32(0xFF00_0000), UInt32(0xFFFF_FFFF))
            func dot() async throws -> UInt32 { Dot.many(try await intake.bytes(4))[0] }
            for part in parts {
                let mask = try await intake.byte()
                if mask & 1 != 0 {
                    try board.put(part, Dot.many(await intake.bytes(part.width * part.height * 4)))
                    continue
                }
                if mask & 2 != 0 { back = try await dot() }
                if mask & 4 != 0 { front = try await dot() }
                try board.fill(part, back)
                guard mask & 8 != 0 else { continue }
                for _ in 0..<(try await intake.byte()) {
                    let color = mask & 16 != 0 ? try await dot() : front
                    let (at, size) = (try await intake.byte(), try await intake.byte())
                    let small = Box(x: part.x + at >> 4, y: part.y + at & 15, width: size >> 4 + 1, height: size & 15 + 1)
                    guard small.x + small.width <= part.x + part.width, small.y + small.height <= part.y + part.height else { throw Trouble.strange("hextile") }
                    try board.fill(small, color)
                }
            }
        }

        // MARK: ZRLE

        private func zrle(_ box: Box, _ packed: [UInt8]) throws {
            // 네모마다 앞에 붙는 한 바이트와 색 표까지
            var strip = Strip(try tiled.open(packed, most: box.width * box.height * 4 + (box.width / 64 + 1) * (box.height / 64 + 1) * 400))
            var dots = [UInt32](repeating: 0, count: 64 * 64)
            try tiles(box, 64) { part in
                let kind = try strip.byte()
                if kind == 1 { return try board.fill(part, strip.dot()) }
                let count = part.width * part.height
                if kind == 0 {
                    for i in 0..<count { dots[i] = try strip.dot() }
                } else if kind <= 16 {
                    try pick(&strip, try colors(&strip, kind), part, &dots)
                } else if kind >= 128, kind != 129 {
                    try runs(&strip, try colors(&strip, kind - 128), count, &dots)
                } else {
                    throw Trouble.strange("zrle \(kind)")
                }
                try dots.withUnsafeBufferPointer { try board.put(part, $0) }
            }
        }

        private func colors(_ strip: inout Strip, _ count: Int) throws -> [UInt32] {
            var all: [UInt32] = []
            for _ in 0..<count { all.append(try strip.dot()) }
            return all
        }

        /// 색 표의 번호를 1, 2, 4 비트로 눌러 담은 것. 줄마다 바이트를 새로 시작한다.
        private func pick(_ strip: inout Strip, _ colors: [UInt32], _ part: Box, _ dots: inout [UInt32]) throws {
            let bits = colors.count <= 2 ? 1 : colors.count <= 4 ? 2 : 4
            for y in 0..<part.height {
                var (byte, left) = (0, 0)
                for x in 0..<part.width {
                    if left == 0 { (byte, left) = (try strip.byte(), 8) }
                    left -= bits
                    let number = byte >> left & (1 << bits - 1)
                    guard number < colors.count else { throw Trouble.strange("zrle 색") }
                    dots[y * part.width + x] = colors[number]
                }
            }
        }

        private func runs(_ strip: inout Strip, _ colors: [UInt32], _ count: Int, _ dots: inout [UInt32]) throws {
            var at = 0
            while at < count {
                let (color, run): (UInt32, Int)
                if colors.isEmpty {
                    (color, run) = (try strip.dot(), try strip.run())
                } else {
                    let number = try strip.byte()
                    guard number & 127 < colors.count else { throw Trouble.strange("zrle 색") }
                    (color, run) = (colors[number & 127], number & 128 == 0 ? 1 : try strip.run())
                }
                guard at + run <= count else { throw Trouble.strange("zrle 길이") }
                for i in at..<at + run { dots[i] = color }
                at += run
            }
        }

        // MARK: Tight

        private func tight(_ box: Box) async throws {
            let head = try await intake.byte()
            for i in 0..<4 where head >> i & 1 == 1 { four[i].reset() }
            switch head >> 4 {
            case 8:
                try board.fill(box, tone(await intake.bytes(3), 0))
            case 9:
                try board.put(box, Self.photo(await intake.bytes(length()), box))
            case 0..<8:
                let stream = four[head >> 4 & 3]
                switch head & 0x40 == 0 ? 0 : try await intake.byte() {
                case 0:
                    let bytes = try await flat(stream, box.width * box.height * 3)
                    try board.put(box, (0..<box.width * box.height).map { tone(bytes, $0 * 3) })
                case 1: try await table(stream, box)
                case 2: try await slope(stream, box)
                default: throw Trouble.strange("tight 거르개")
                }
            default: throw Trouble.strange("tight \(head)")
            }
        }

        private func tone(_ bytes: [UInt8], _ at: Int) -> UInt32 { Dot.make(red: bytes[at], green: bytes[at + 1], blue: bytes[at + 2]) }

        /// 일곱 비트씩 세 바이트까지 이어지는 길이.
        private func length() async throws -> Int {
            var sum = 0
            for shift in [0, 7, 14] {
                let byte = try await intake.byte()
                sum |= (shift == 14 ? byte : byte & 127) << shift
                if byte & 128 == 0 { break }
            }
            return sum
        }

        /// 열두 바이트보다 작으면 누르지 않고 온다.
        private func flat(_ stream: Puff, _ size: Int) async throws -> [UInt8] {
            if size < 12 { return try await intake.bytes(size) }
            let bytes = try stream.open(await intake.bytes(length()), most: size)
            guard bytes.count == size else { throw Trouble.strange("tight 모자람") }
            return bytes
        }

        private func table(_ stream: Puff, _ box: Box) async throws {
            let count = try await intake.byte() + 1
            let raw = try await intake.bytes(count * 3)
            let colors = (0..<count).map { tone(raw, $0 * 3) }
            let line = count == 2 ? (box.width + 7) / 8 : box.width
            let bytes = try await flat(stream, line * box.height)
            var dots = [UInt32](repeating: 0, count: box.width * box.height)
            for y in 0..<box.height {
                for x in 0..<box.width {
                    let number = count == 2 ? Int(bytes[y * line + x / 8] >> (7 - x % 8) & 1) : Int(bytes[y * line + x])
                    guard number < count else { throw Trouble.strange("tight 색") }
                    dots[y * box.width + x] = colors[number]
                }
            }
            try board.put(box, dots)
        }

        /// 왼쪽과 위쪽 점으로 짐작한 색과의 차이만 온 것.
        private func slope(_ stream: Puff, _ box: Box) async throws {
            var bytes = try await flat(stream, box.width * box.height * 3)
            let line = box.width * 3
            for y in 0..<box.height {
                for i in 0..<line {
                    let at = y * line + i
                    let left = i >= 3 ? Int(bytes[at - 3]) : 0
                    let up = y > 0 ? Int(bytes[at - line]) : 0
                    let corner = i >= 3 && y > 0 ? Int(bytes[at - line - 3]) : 0
                    bytes[at] = bytes[at] &+ UInt8(min(max(left + up - corner, 0), 255))
                }
            }
            try board.put(box, (0..<box.width * box.height).map { tone(bytes, $0 * 3) })
        }

        private static func photo(_ data: [UInt8], _ box: Box) throws -> [UInt32] {
            guard let source = CGImageSourceCreateWithData(Data(data) as CFData, nil), let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
                image.width == box.width, image.height == box.height, let space = CGColorSpace(name: CGColorSpace.sRGB)
            else { throw Trouble.strange("사진") }
            var dots = [UInt32](repeating: 0, count: box.width * box.height)
            let isDrawn = dots.withUnsafeMutableBytes { raw in
                let pen = CGContext(
                    data: raw.baseAddress, width: box.width, height: box.height, bitsPerComponent: 8, bytesPerRow: box.width * 4, space: space,
                    bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
                pen?.draw(image, in: CGRect(x: 0, y: 0, width: box.width, height: box.height))
                return pen != nil
            }
            guard isDrawn else { throw Trouble.strange("사진") }
            return dots
        }

        // MARK: 커서

        /// 커서 모양. 가려진 점은 비운다. 크기가 0 이면 nil.
        func cursor(_ box: Box) async throws -> Cursor? {
            guard box.width <= 512, box.height <= 512 else { throw Trouble.strange("커서") }
            var dots = Dot.many(try await intake.bytes(box.width * box.height * 4))
            let line = (box.width + 7) / 8
            let mask = try await intake.bytes(line * box.height)
            guard !dots.isEmpty else { return nil }
            for i in dots.indices where mask[i / box.width * line + i % box.width / 8] >> (7 - i % box.width % 8) & 1 == 0 { dots[i] = 0 }
            return Cursor(dots: dots, width: box.width, height: box.height, x: box.x, y: box.y)
        }
    }

    struct Cursor: Sendable, Equatable {
        let dots: [UInt32]
        let width: Int
        let height: Int
        /// 가리키는 점
        let x: Int
        let y: Int

        var image: CGImage? {
            guard let space = CGColorSpace(name: CGColorSpace.sRGB), let from = CGDataProvider(data: dots.withUnsafeBytes { Data($0) } as CFData) else { return nil }
            let info = CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
            return CGImage(
                width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4, space: space, bitmapInfo: info,
                provider: from, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
        }
    }
}
