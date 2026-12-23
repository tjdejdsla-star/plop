import Foundation

nonisolated extension Far {
    /// Mac 화면 공유까지 이어진 길. 여기로는 바이트만 오간다.
    struct Road: Sendable {
        var chunks: AsyncThrowingStream<Data, any Error>
        var send: @Sendable (Data) -> Void
        var close: @Sendable () -> Void
    }

    /// Mac 에 로그인할 때 쓰는 이름과 암호.
    struct Login: Sendable, Equatable {
        var user: String
        var password: String
    }

    enum Quality: String, CaseIterable, Sendable {
        case sharp, light

        /// 앞에 둔 것을 먼저 쓴다. -32…-23 은 사진의 질, -256…-247 은 누르는 세기
        fileprivate var codes: [Int32] {
            let ways: [Brush.Way] = [.tight, .zrle, .hextile, .zlib, .copy, .raw]
            return ways.map(\.rawValue) + [Sign.size, Sign.last, Sign.cursor] + (self == .sharp ? [-25, -254] : [-31, -247])
        }
        /// 다음 그림을 청하기 앞에 쉬는 틈. 망이 느리면 덜 자주 받아야 누르는 것이 밀리지 않는다.
        fileprivate var rest: Duration { self == .sharp ? .zero : .milliseconds(180) }
    }

    /// 그림이 아닌 소식의 번호
    fileprivate enum Sign {
        static let size: Int32 = -223, last: Int32 = -224, cursor: Int32 = -239
    }

    enum News: Sendable {
        case opened(width: Int, height: Int, name: String)
        case resized(width: Int, height: Int)
        case drawn([Tile])
        case cursor(Cursor?)
    }

    /// Mac 화면을 읽는 눈. 화면 밖에서 풀고 그려, 바뀐 조각만 내놓는다.
    actor Eye {
        private let road: Road
        private let login: Login
        private let intake: Intake
        private let board = Board()
        private let brush: Brush
        private let tell: @Sendable (News) async -> Void
        private var quality: Quality
        private var isOpen = false
        private var waiting: Task<Void, Never>?

        init(_ road: Road, _ login: Login, quality: Quality, tell: @escaping @Sendable (News) async -> Void) {
            (self.road, self.login, self.quality, self.tell) = (road, login, quality, tell)
            intake = Intake(road.chunks)
            brush = Brush(board, intake)
        }

        /// 끊길 때까지 읽는다. 사람이 끊었으면 nil.
        func watch() async -> Trouble? {
            defer { road.close() }
            do {
                try await greet()
                while true { try await listen() }
            } catch {
                waiting?.cancel()
                if Task.isCancelled || error is CancellationError { return nil }
                return error as? Trouble ?? .cut
            }
        }

        func use(_ new: Quality) {
            guard new != quality else { return }
            quality = new
            if isOpen { say(codes) }
        }

        func take(back tiles: [Tile]) { board.take(back: tiles.map(\.surface)) }

        private func say(_ bytes: [UInt8]) { road.send(Data(bytes)) }

        private static func four(_ value: UInt32) -> [UInt8] { [24, 16, 8, 0].map { UInt8(truncatingIfNeeded: value >> $0) } }
        private static func two(_ value: Int) -> [UInt8] { [UInt8(truncatingIfNeeded: value >> 8), UInt8(truncatingIfNeeded: value)] }

        // MARK: 인사

        private func greet() async throws {
            guard String(decoding: try await intake.bytes(12), as: UTF8.self).hasPrefix("RFB ") else { throw Trouble.strange("인사") }
            say(Array("RFB 003.008\n".utf8))
            let count = try await intake.byte()
            if count == 0 { throw await refused() }
            try await prove(intake.bytes(count))
            if try await intake.four() != 0 { throw await refused() }
            say([1]) // 다른 사람이 보고 있어도 함께 본다
            let (width, height) = (try await intake.pair(), try await intake.pair())
            try await intake.skip(16)
            let name = String(decoding: try await intake.bytes(Int(min(intake.four(), 1 << 16))), as: UTF8.self)
            // 네 바이트에 파랑, 초록, 빨강, 빈칸. 화면에 그대로 옮길 수 있는 차례다
            say([0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0])
            say(codes)
            try board.resize(width, height)
            isOpen = true
            await tell(.opened(width: width, height: height, name: name))
            ask(isNew: true)
        }

        private var codes: [UInt8] {
            let all = quality.codes
            return [2, 0] + Self.two(all.count) + all.flatMap { Self.four(UInt32(bitPattern: $0)) }
        }

        private func prove(_ ways: [UInt8]) async throws {
            if ways.contains(30) {
                say([30])
                let generator = try await intake.bytes(2)
                let size = try await intake.pair()
                guard (16...1024).contains(size) else { throw Trouble.strange("열쇠 \(size)") }
                let (prime, theirs) = (try await intake.bytes(size), try await intake.bytes(size))
                guard let sealed = Lock.seal(generator: generator, prime: prime, theirs: theirs, user: login.user, password: login.password) else { throw Trouble.strange("로그인") }
                say(sealed)
            } else if ways.contains(2) {
                say([2])
                guard let answer = Lock.answer(try await intake.bytes(16), password: login.password) else { throw Trouble.strange("로그인") }
                say(answer)
            } else if ways.contains(1) {
                // Mac 의 화면 공유는 늘 암호를 묻는다. 묻지 않는 것은 다른 프로그램이다
                throw Trouble.strange("암호를 묻지 않음")
            } else {
                throw Trouble.strange("로그인 방식 \(ways)")
            }
        }

        private func refused() async -> Trouble {
            guard let size = try? await intake.four(), let why = try? await intake.bytes(Int(min(size, 4096))) else { return .wrongPassword }
            return String(decoding: why, as: UTF8.self).lowercased().contains("too many") ? .lockedOut : .wrongPassword
        }

        // MARK: 듣기

        private func listen() async throws {
            switch try await intake.byte() {
            case 0: try await update()
            case 1: // 색 표. 쓰지 않는다
                try await intake.skip(3)
                try await intake.skip(intake.pair() * 6)
            case 2: break // 종소리
            case 3: // 복사한 글. 글자가 깨지는 옛 꼴이라 클립보드는 본체로 주고받는다
                try await intake.skip(3)
                try await intake.skip(Int(intake.four()))
            case 150: break
            case 248:
                try await intake.skip(7)
                try await intake.skip(intake.byte())
            case let kind: throw Trouble.strange("소식 \(kind)")
            }
        }

        private func update() async throws {
            try await intake.skip(1)
            var isResized = false
            for _ in 0..<(try await intake.pair()) {
                let box = Box(x: try await intake.pair(), y: try await intake.pair(), width: try await intake.pair(), height: try await intake.pair())
                let code = Int32(bitPattern: try await intake.four())
                if code == Sign.last { break }
                switch code {
                case Sign.size:
                    try board.resize(box.width, box.height)
                    isResized = true
                case Sign.cursor: await tell(.cursor(try await brush.cursor(box)))
                default:
                    guard let way = Brush.Way(rawValue: code) else { throw Trouble.strange("그림 \(code)") }
                    try await brush.draw(way, box)
                }
            }
            if isResized { await tell(.resized(width: board.width, height: board.height)) }
            let tiles = board.changed()
            // 화면이 받아 갈 때까지 기다린다. 다 그리기 앞에 또 청하면 뒤로 밀리기만 한다
            if !tiles.isEmpty { await tell(.drawn(tiles)) }
            ask(isNew: isResized)
        }

        private func ask(isNew: Bool) {
            let call = [3, isNew ? 0 : 1] + Self.two(0) + Self.two(0) + Self.two(board.width) + Self.two(board.height)
            guard quality.rest > .zero, !isNew else { return say(call) }
            waiting = Task {
                try? await Task.sleep(for: quality.rest)
                if !Task.isCancelled { say(call) }
            }
        }

        // MARK: 누르기

        func point(_ x: Int, _ y: Int, _ buttons: UInt8) {
            guard isOpen else { return }
            say([5, buttons] + Self.two(min(max(x, 0), board.width - 1)) + Self.two(min(max(y, 0), board.height - 1)))
        }

        /// 누른 채로 두거나(isDown) 뗀다.
        func press(_ key: UInt32, isDown: Bool) {
            guard isOpen else { return }
            say([4, isDown ? 1 : 0, 0, 0] + Self.four(key))
        }
    }
}
