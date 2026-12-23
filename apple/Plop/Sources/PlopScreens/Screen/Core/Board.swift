import Foundation
import IOSurface

nonisolated extension Far {
    struct Box: Hashable, Sendable {
        var x: Int, y: Int, width: Int, height: Int

        func inside(_ columns: Int, _ rows: Int) -> Bool { x >= 0 && y >= 0 && width >= 0 && height >= 0 && x + width <= columns && y + height <= rows }
    }

    /// 화면에 끼울 조각 하나. 그리는 쪽이 베끼지 않고 그대로 읽는다. 돌려받은 것만 다시 쓴다.
    struct Tile: @unchecked Sendable {
        let at: Int
        let box: Box
        let surface: IOSurface
    }

    /// Mac 화면의 그림 한 장. 바뀐 네모가 걸친 조각만 새 판에 옮겨 내놓는다.
    final class Board {
        /// 조각 한 변. 크면 조금 바뀌어도 많이 옮기고, 작으면 조각이 너무 많아진다.
        static let side = 512

        private(set) var width = 0
        private(set) var height = 0
        private var dots: [UInt32] = []
        private var dirty: Set<Int> = []
        private var spare: [IOSurface] = []

        var columns: Int { (width + Self.side - 1) / Self.side }

        func resize(_ width: Int, _ height: Int) throws {
            guard width > 0, height > 0, width <= 16_384, height <= 16_384 else { throw Trouble.strange("화면 \(width)x\(height)") }
            guard (width, height) != (self.width, self.height) else { return }
            (self.width, self.height) = (width, height)
            dots = Array(repeating: 0xFF00_0000, count: width * height)
            spare = []
            dirty = Set(0..<columns * ((height + Self.side - 1) / Self.side))
        }

        private func check(_ box: Box) throws {
            guard box.inside(width, height) else { throw Trouble.strange("화면 밖 \(box)") }
        }

        private func touch(_ box: Box) {
            guard box.width > 0, box.height > 0 else { return }
            for row in box.y / Self.side...(box.y + box.height - 1) / Self.side {
                for column in box.x / Self.side...(box.x + box.width - 1) / Self.side { dirty.insert(row * columns + column) }
            }
        }

        func fill(_ box: Box, _ dot: UInt32) throws {
            try check(box)
            dots.withUnsafeMutableBufferPointer { all in
                for y in box.y..<box.y + box.height { all.baseAddress!.advanced(by: y * width + box.x).update(repeating: dot, count: box.width) }
            }
            touch(box)
        }

        /// 네모를 채우는 점들. 왼쪽 위에서부터 줄마다.
        func put(_ box: Box, _ new: UnsafeBufferPointer<UInt32>) throws {
            try check(box)
            guard new.count >= box.width * box.height else { throw Trouble.strange("모자람") }
            guard let from = new.baseAddress else { return }
            dots.withUnsafeMutableBufferPointer { all in
                for row in 0..<box.height {
                    all.baseAddress!.advanced(by: (box.y + row) * width + box.x).update(from: from.advanced(by: row * box.width), count: box.width)
                }
            }
            touch(box)
        }

        func put(_ box: Box, _ new: [UInt32]) throws { try new.withUnsafeBufferPointer { try put(box, $0) } }

        /// 화면 안의 다른 자리에서 옮겨 온다. 겹쳐도 되게 옮기는 쪽의 반대편부터.
        func move(_ box: Box, from x: Int, _ y: Int) throws {
            try check(box)
            try check(Box(x: x, y: y, width: box.width, height: box.height))
            dots.withUnsafeMutableBufferPointer { all in
                let rows = Array(0..<box.height)
                for row in y < box.y ? rows.reversed() : rows {
                    let (to, from) = (all.baseAddress! + (box.y + row) * width + box.x, all.baseAddress! + (y + row) * width + x)
                    memmove(to, from, box.width * 4)
                }
            }
            touch(box)
        }

        // MARK: 내놓기

        func take(back surfaces: [IOSurface]) { spare += surfaces.prefix(max(0, 24 - spare.count)) }

        /// 지난번 뒤로 바뀐 조각들.
        func changed() -> [Tile] {
            defer { dirty = [] }
            return dirty.sorted().compactMap { at in
                let (x, y) = (at % columns * Self.side, at / columns * Self.side)
                let box = Box(x: x, y: y, width: min(Self.side, width - x), height: min(Self.side, height - y))
                return blank(box).map { surface in
                    copy(box, to: surface)
                    return Tile(at: at, box: box, surface: surface)
                }
            }
        }

        private func blank(_ box: Box) -> IOSurface? {
            if let at = spare.firstIndex(where: { $0.width == box.width && $0.height == box.height && !$0.isInUse }) { return spare.remove(at: at) }
            return IOSurface(properties: [.width: box.width, .height: box.height, .bytesPerElement: 4, .pixelFormat: 0x4247_5241])
        }

        private func copy(_ box: Box, to surface: IOSurface) {
            surface.lock(options: [], seed: nil)
            defer { surface.unlock(options: [], seed: nil) }
            dots.withUnsafeBufferPointer { all in
                for row in 0..<box.height {
                    memcpy(surface.baseAddress + row * surface.bytesPerRow, all.baseAddress! + (box.y + row) * width + box.x, box.width * 4)
                }
            }
        }

        /// 시험에서 점 하나를 본다.
        subscript(x: Int, y: Int) -> UInt32 { dots[y * width + x] }
    }
}
