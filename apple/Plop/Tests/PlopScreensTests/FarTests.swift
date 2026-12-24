import CoreGraphics
import CryptoKit
import Foundation
import PlopData
import Synchronization
import Testing
import zlib

@testable import PlopScreens

private func road(_ bytes: [UInt8], by step: Int = 7) -> AsyncThrowingStream<Data, any Error> {
    AsyncThrowingStream { line in
        for at in stride(from: 0, to: bytes.count, by: step) { line.yield(Data(bytes[at..<min(at + step, bytes.count)])) }
        line.finish()
    }
}

private func packed(_ raw: [UInt8]) -> [UInt8] {
    var size = compressBound(uLong(raw.count))
    var out = [UInt8](repeating: 0, count: Int(size))
    compress(&out, &size, raw, uLong(raw.count))
    return Array(out.prefix(Int(size)))
}

private func four(_ value: Int) -> [UInt8] { [24, 16, 8, 0].map { UInt8(truncatingIfNeeded: value >> $0) } }
private let red: UInt32 = 0xFFFF_0000, green: UInt32 = 0xFF00_FF00, blue: UInt32 = 0xFF00_00FF

private func paint(_ way: Far.Brush.Way, _ box: Far.Box, _ bytes: [UInt8], on size: (Int, Int) = (70, 20)) async throws -> Far.Board {
    let board = Far.Board()
    try board.resize(size.0, size.1)
    try await Far.Brush(board, Far.Intake(road(bytes))).draw(way, box)
    return board
}

/// Mac 화면 보기의 셈들. 진짜 화면 공유에는 닿지 않는다.
struct FarTests {
    /// 로그인하는 셈. 견줄 값은 다른 도구(파이썬과 openssl)로 셈한 것이다.
    struct Lock {
        @Test func small_and_large_powers_match() throws {
            #expect(Far.Field([23])?.power([5], [6]) == [8])
            #expect(Far.Field([22]) == nil, "짝수는 법으로 쓰지 않는다")
            let prime = """
                FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F14374FE1356D\
                6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7EDEE386BFB5A899FA5AE9F24117C4B1FE649286651ECE65381FFFFFFFFFFFFFFFF
                """
            let bytes = stride(from: 0, to: prime.count, by: 2).map { UInt8(prime.dropFirst($0).prefix(2), radix: 16)! }
            let field = try #require(Far.Field(bytes))
            let made = field.power((0..<128).map { UInt8(($0 * 13 + 5) % 256) }, (0..<128).map { UInt8(($0 * 7 + 3) % 256) })
            #expect(Insecure.MD5.hash(data: made).map { String(format: "%02x", $0) }.joined() == "27553f43be56c6d0bbb7172e214b9285")
        }

        @Test func the_old_question_is_answered() {
            let answer = Far.Lock.answer((0..<16).map { $0 }, password: "made-up")
            #expect(answer?.map { String(format: "%02x", $0) }.joined() == "67e91069a926049bc7c077ccf9483e1b")
        }

        @Test func the_letter_hides_the_password() throws {
            let sealed = try #require(Far.Lock.seal(generator: [5], prime: [23], theirs: [8], user: "tester", password: "made-up", mine: [6]))
            #expect(sealed.count == 129 && sealed.last == 8)
            #expect(!String(decoding: sealed, as: UTF8.self).contains("made-up"))
        }
    }
    /// 온 네모를 그리는 것.
    struct Brush {
        @Test func raw_and_copy() async throws {
            let raw: [UInt8] = [255, 0, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 255, 255, 255, 0]
            let board = try await paint(.raw, .init(x: 1, y: 2, width: 2, height: 2), raw)
            #expect([board[1, 2], board[2, 2], board[1, 3], board[2, 3]] == [blue, green, red, 0xFFFF_FFFF])
            try await Far.Brush(board, Far.Intake(road([0, 1, 0, 2]))).draw(.copy, .init(x: 1, y: 3, width: 2, height: 2))
            #expect([board[1, 3], board[2, 3], board[1, 4], board[2, 4]] == [blue, green, red, 0xFFFF_FFFF], "겹쳐 옮겨도 망가지지 않는다")
        }

        @Test func zrle_tiles_of_every_kind() async throws {
            // 64x2 한 칸은 한 색, 6x2 한 칸은 두 색 표
            let two: [UInt8] = [2, 0, 0, 255, 0, 255, 0, 0b0101_0100, 0b1010_1000]
            var board = try await paint(.zrle, .init(x: 0, y: 0, width: 70, height: 2), four(packed([1, 255, 0, 0] + two).count) + packed([1, 255, 0, 0] + two))
            #expect([board[0, 0], board[63, 1], board[64, 0], board[65, 0], board[64, 1], board[65, 1]] == [blue, blue, red, green, green, red])
            // 이어지는 것: 색을 그대로, 그리고 색 표로
            for tile in [[128, 0, 0, 255, 4, 0, 255, 0, 2], [130, 0, 0, 255, 0, 255, 0, 128, 4, 129, 2]] as [[UInt8]] {
                board = try await paint(.zrle, .init(x: 0, y: 0, width: 4, height: 2), four(packed(tile).count) + packed(tile))
                #expect([board[0, 0], board[0, 1], board[1, 1], board[3, 1]] == [red, red, green, green])
            }
        }

        @Test func hextile_and_tight() async throws {
            var board = try await paint(.hextile, .init(x: 0, y: 0, width: 16, height: 16), [2 | 4 | 8, 0, 0, 255, 0, 0, 255, 0, 0, 1, 0x21, 0x10])
            #expect([board[0, 0], board[2, 1], board[3, 1], board[4, 1]] == [red, green, green, red])
            board = try await paint(.tight, .init(x: 0, y: 0, width: 3, height: 1), [0x80, 0, 255, 0])
            #expect(board[2, 0] == green)
            board = try await paint(.tight, .init(x: 0, y: 0, width: 9, height: 1), [0x40, 1, 1, 255, 0, 0, 0, 0, 255, 0b0100_0000, 0b1000_0000])
            #expect([board[0, 0], board[1, 0], board[8, 0]] == [red, blue, blue])
            board = try await paint(.tight, .init(x: 0, y: 0, width: 2, height: 1), [0x40, 2, 10, 20, 30, 5, 5, 5])
            #expect(board[1, 0] == 0xFF0F_1923, "앞의 점에 더한 색")
        }

        @Test func nonsense_is_refused_not_drawn() async {
            await #expect(throws: Far.Trouble.self) { _ = try await paint(.raw, .init(x: 60, y: 0, width: 20, height: 1), []) }
            await #expect(throws: Far.Trouble.self) { _ = try await paint(.zrle, .init(x: 0, y: 0, width: 4, height: 2), four(packed([17]).count) + packed([17])) }
            await #expect(throws: Far.Trouble.cut) { _ = try await paint(.raw, .init(x: 0, y: 0, width: 4, height: 2), [1, 2, 3]) }
        }

        @Test func only_touched_tiles_come_out() throws {
            let board = Far.Board()
            try board.resize(1200, 700)
            #expect(board.changed().count == 6 && board.changed().isEmpty)
            try board.fill(.init(x: 510, y: 10, width: 4, height: 4), red)
            #expect(board.changed().map(\.at) == [0, 1])
        }
    }
    /// 처음부터 끝까지: 인사하고, 로그인하고, 그림을 받는다.
    struct Eye {
        private final class Diary: Sendable {
            let news = Mutex<[String]>([])
            let sent = Mutex(Data())
        }

        private func look(_ bytes: [UInt8]) async -> (Far.Trouble?, Diary) {
            let diary = Diary()
            let road = Far.Road(chunks: road(bytes), send: { data in diary.sent.withLock { $0 += data } }, close: {})
            let eye = Far.Eye(road, Far.Login(user: "tester", password: "made-up"), quality: .sharp) { news in
                let word = switch news {
                case .opened(let width, let height, let name): "열림 \(width)x\(height) \(name)"
                case .resized(let width, let height): "크기 \(width)x\(height)"
                case .drawn(let tiles): "그림 \(tiles.count)"
                case .cursor(let cursor): "커서 \(cursor?.width ?? 0)"
                }
                diary.news.withLock { $0.append(word) }
            }
            return (await eye.watch(), diary)
        }

        private let hello = Array("RFB 003.889\n".utf8)

        @Test func a_whole_visit() async {
            let start = hello + [1, 2] + (0..<16).map { $0 } + four(0) + [0, 4, 0, 2] + [UInt8](repeating: 0, count: 16) + four(4) + Array("fake".utf8)
            let picture: [UInt8] = [0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1] + four(0) + [255, 0, 0, 0]
            let larger: [UInt8] = [0, 0, 0, 1, 0, 0, 0, 0, 0, 8, 0, 8] + four(-223)
            let (why, diary) = await look(start + picture + larger)
            #expect(why == .cut)
            #expect(diary.news.withLock { $0 } == ["열림 4x2 fake", "그림 1", "크기 8x8", "그림 1"])
            let sent = diary.sent.withLock { [UInt8]($0) }
            #expect(sent.starts(with: Array("RFB 003.008\n".utf8) + [2, 0x67, 0xe9]))
            #expect(!String(decoding: sent, as: UTF8.self).contains("made-up"))
        }

        @Test func refusals_are_told_apart() async {
            func no(_ words: String) -> [UInt8] { hello + [1, 2] + [UInt8](repeating: 1, count: 16) + four(1) + four(words.utf8.count) + Array(words.utf8) }
            #expect(await look(no("Authentication failed")).0 == .wrongPassword)
            #expect(await look(no("Too many authentication failures")).0 == .lockedOut)
            #expect(await look(hello + [1, 1]).0 == .strange("암호를 묻지 않음"))
        }
    }
    /// 손가락과, 폰의 유리에 놓이는 자리.
    struct Touch {
        @Test func one_finger() {
            var fingers = Far.Fingers()
            #expect(fingers.down(0, .zero, 0).isEmpty)
            #expect(fingers.up(0, 0.1) == [.tap(.zero)])
            _ = fingers.down(0, .zero, 1)
            #expect(fingers.move([0: CGPoint(x: 4, y: 0)], 1.01).isEmpty, "조금 떨린 것")
            #expect(fingers.move([0: CGPoint(x: 20, y: 0)], 1.02) == [.slide(CGPoint(x: 20, y: 0), by: CGPoint(x: 20, y: 0))])
            #expect(fingers.wait().isEmpty, "민 뒤에는 길게 누른 것이 아니다")
            #expect(fingers.up(0, 2).isEmpty)
        }

        @Test func holding_then_dragging_always_lets_go() {
            var fingers = Far.Fingers()
            _ = fingers.down(0, .zero, 0)
            #expect(fingers.wait() == [.hold(.zero)])
            let far = CGPoint(x: 30, y: 0)
            #expect(fingers.move([0: far], 1) == [.grab(.zero), .drag(far, by: far)])
            #expect(fingers.up(0, 2, isLost: true) == [.drop], "전화가 와도 누른 채 남지 않는다")
            _ = fingers.down(0, .zero, 3)
            _ = fingers.wait()
            _ = fingers.move([0: far], 4)
            #expect(fingers.down(1, .zero, 5) == [.drop], "손가락이 하나 더 와도")
        }

        @Test func two_fingers() {
            var fingers = Far.Fingers()
            _ = fingers.down(0, .zero, 0)
            _ = fingers.down(1, CGPoint(x: 100, y: 0), 0.02)
            #expect(fingers.up(0, 0.1) == [.tapTwo(CGPoint(x: 50, y: 0))] && fingers.up(1, 0.12).isEmpty)
            _ = fingers.down(0, .zero, 1)
            _ = fingers.down(1, CGPoint(x: 100, y: 0), 1)
            #expect(fingers.move([0: CGPoint(x: 0, y: 30), 1: CGPoint(x: 100, y: 30)], 1.1) == [.scroll(CGPoint(x: 50, y: 30), by: CGPoint(x: 0, y: 30))])
            _ = (fingers.up(0, 2), fingers.up(1, 2))
            _ = fingers.down(0, .zero, 3)
            _ = fingers.down(1, CGPoint(x: 100, y: 0), 3)
            #expect(fingers.move([0: CGPoint(x: -50, y: 0), 1: CGPoint(x: 150, y: 0)], 3.1) == [.pinch(2, at: CGPoint(x: 50, y: 0), by: .zero)])
        }

        @Test func the_camera_keeps_what_is_under_the_finger() {
            var camera = Far.Camera()
            camera.fit(CGRect(x: 0, y: 50, width: 400, height: 700))
            camera.use(CGSize(width: 1600, height: 1000))
            #expect(camera.scale == 0.25 && camera.point(of: CGPoint(x: 800, y: 500)) == CGPoint(x: 200, y: 400) && !camera.isLoose)
            let (finger, under) = (CGPoint(x: 200, y: 400), camera.spot(at: CGPoint(x: 200, y: 400)))
            camera.zoom(4, at: finger)
            #expect(camera.scale == 1 && camera.spot(at: finger) == under && camera.isLoose)
            camera.pan(CGPoint(x: 9999, y: 0))
            #expect(camera.spot(at: CGPoint(x: 0, y: 400)).x == 0, "빈 곳이 들어오지 않는다")
            camera.fit(CGRect(x: 0, y: 50, width: 400, height: 400))
            #expect(camera.scale == 1, "글자판이 올라와도 크기는 그대로")
            camera.zoom(0.01, at: finger)
            #expect(!camera.isLoose)
        }

        @Test func the_view_goes_round_the_monitors() {
            var camera = Far.Camera()
            camera.fit(CGRect(x: 0, y: 0, width: 400, height: 700))
            camera.use(CGSize(width: 4000, height: 1000), [CGRect(x: 0, y: 0, width: 2000, height: 1000), CGRect(x: 2000, y: 0, width: 2000, height: 1000)])
            #expect(camera.look == .part(0) && camera.scale == 0.2, "모니터가 여럿이면 첫 모니터부터")
            camera.follow(CGPoint(x: 2400, y: 500))
            #expect(camera.point(of: CGPoint(x: 2400, y: 500)).x == 336, "커서가 옆 모니터로 가면 따라간다")
            camera.next(around: .zero)
            #expect(camera.look == .part(1) && camera.spot(at: .zero).x == 2000)
            camera.next(around: .zero)
            #expect(camera.look == .whole && camera.scale == 0.1 && !camera.pans(CGPoint(x: 9, y: 0)))
            camera.use(CGSize(width: 1600, height: 1000))
            camera.next(around: CGPoint(x: 800, y: 500))
            #expect(camera.isLoose && camera.scale == 0.625 && camera.pans(CGPoint(x: 9, y: 0)) && !camera.pans(CGPoint(x: 0, y: 9)))
            camera.step(0.0001, on: .zero)
            #expect(camera.look == .whole)
        }

        @Test func an_ask_on_the_mac_fills_the_glass() throws {
            let ask = try #require(MacAsk(["id": 7, "kind": "permission", "x": 0.4, "y": 0.3, "w": 0.2, "h": 0.2]))
            #expect(ask.canAnswerAfar && ask.place == CGRect(x: 0.4, y: 0.3, width: 0.2, height: 0.2))
            #expect(MacAsk(["id": 8, "kind": "password", "x": 0, "y": 0, "w": 1, "h": 1])?.canAnswerAfar == false)
            #expect(MacAsk(["id": 9]) == nil, "자리를 모르면 데려갈 수 없다")
            var camera = Far.Camera()
            camera.fit(CGRect(x: 0, y: 0, width: 400, height: 700))
            camera.use(CGSize(width: 1600, height: 1000))
            camera.look(at: CGRect(x: 640, y: 300, width: 320, height: 200))
            #expect(camera.scale == 1.25 && camera.point(of: CGPoint(x: 800, y: 400)) == CGPoint(x: 200, y: 350))
            camera.look(at: .zero)
            #expect(camera.scale == 1.25)
        }

        @Test func monitors_are_found_in_the_picture() {
            let two = [ScreenState.Display(x: 0, y: 0, width: 1000, height: 500), .init(x: -1000, y: 0, width: 1000, height: 500)]
            #expect(Far.Camera.parts(two, in: CGSize(width: 4000, height: 1000)) == [CGRect(x: 0, y: 0, width: 2000, height: 1000), CGRect(x: 2000, y: 0, width: 2000, height: 1000)])
            #expect(Far.Camera.parts(two, in: CGSize(width: 2000, height: 1000)).isEmpty && Far.Camera.parts([two[0]], in: CGSize(width: 2000, height: 1000)).isEmpty)
        }

        @Test func keys_go_down_with_their_companions() {
            let sent = Mutex<[[UInt8]]>([])
            let hand = Far.Hand(road: Far.Road(chunks: road([]), send: { data in sent.withLock { $0.append([UInt8](data)) } }, close: {}), width: 100, height: 100)
            hand.strike(Far.Keys.of("v"), with: [.command])
            hand.point(CGPoint(x: 500, y: -3), .left)
            #expect(sent.withLock { $0 } == [[4, 1, 0, 0, 0, 0, 0xFF, 0xEB], [4, 1, 0, 0, 0, 0, 0, 0x76], [4, 0, 0, 0, 0, 0, 0, 0x76], [4, 0, 0, 0, 0, 0, 0xFF, 0xEB], [5, 1, 0, 99, 0, 0]])
            #expect(Far.Keys.of("한") == [0x0100_D55C])
        }

        @Test func korean_waits_until_a_letter_is_whole() {
            var typing = Term.Typing()
            #expect([typing.take("\u{200B}ㅎ"), typing.take("\u{200B}하"), typing.take("\u{200B}한")] == ["", "", ""] && typing.making == "한")
            #expect(typing.take("\u{200B}한ㄱ") == "한" && typing.making == "ㄱ")
            #expect(typing.take("\u{200B}한그") == "" && typing.finish() == "그" && typing.making.isEmpty)
            #expect(typing.take("\u{200B}ls") == "ls")
        }
    }
}
