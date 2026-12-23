import CryptoKit
import Foundation
import Network
import Synchronization

/// 시험용 서버 쪽 연결 하나: HTTP 요청을 읽고, 바라면 웹소켓이 된다. 어느 주소로 왔는지 알아야 해서 손으로 짠다.
actor Socket {
    struct Head {
        var method = ""
        var path = ""
        var headers: [String: String] = [:]
    }
    struct Over: Error {}

    nonisolated let link: NWConnection
    private var buffer = Data()

    init(_ link: NWConnection) {
        self.link = link
        link.start(queue: DispatchQueue(label: "test.socket"))
    }

    // MARK: 읽기

    private func fill() async throws {
        let piece: Data = try await withCheckedThrowingContinuation { go in
            link.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { data, _, _, _ in
                if let data, !data.isEmpty { go.resume(returning: data) } else { go.resume(throwing: Over()) }
            }
        }
        buffer.append(piece)
    }

    func take(_ n: Int) async throws -> Data {
        while buffer.count < n { try await fill() }
        defer { buffer = Data(buffer.dropFirst(n)) }
        return Data(buffer.prefix(n))
    }

    func head() async throws -> Head {
        while buffer.range(of: Data("\r\n\r\n".utf8)) == nil { try await fill() }
        let end = buffer.range(of: Data("\r\n\r\n".utf8))!.upperBound
        let lines = String(decoding: buffer[..<end], as: UTF8.self).components(separatedBy: "\r\n")
        buffer = Data(buffer[end...])
        let first = lines[0].split(separator: " ")
        var head = Head(method: String(first[0]), path: String(first[1]))
        for line in lines.dropFirst() {
            guard let colon = line.firstIndex(of: ":") else { continue }
            head.headers[line[..<colon].lowercased()] = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
        }
        return head
    }

    /// 다음 상자. 저쪽이 닫으면 던진다. ping 과 pong 은 건너뛴다.
    func read() async throws -> Data {
        while true {
            let start = [UInt8](try await take(2))
            var size = Int(start[1] & 0x7F)
            if size >= 126 { size = try await take(size == 126 ? 2 : 8).reduce(0) { $0 << 8 | Int($1) } }
            let mask = [UInt8](try await take(4))
            var body = [UInt8](try await take(size))
            body.withUnsafeMutableBufferPointer { b in for i in 0..<b.count { b[i] ^= mask[i & 3] } }
            switch start[0] & 0x0F {
            case 8: throw Over()
            case 9: await write(Data(body), kind: 10)
            case 10: continue
            default: return Data(body)
            }
        }
    }

    // MARK: 쓰기

    func accept(_ head: Head) async {
        let key = (head.headers["sec-websocket-key"] ?? "") + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        let answer = Data(Insecure.SHA1.hash(data: Data(key.utf8))).base64EncodedString()
        await put(Data("HTTP/1.1 101 OK\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: \(answer)\r\n\r\n".utf8))
    }

    func reply(_ status: Int, _ json: Any) async {
        let body = try! JSONSerialization.data(withJSONObject: json)
        await put(Data("HTTP/1.1 \(status) X\r\nContent-Type: application/json\r\nContent-Length: \(body.count)\r\nConnection: close\r\n\r\n".utf8) + body)
        cut()
    }

    func write(_ body: Data, kind: UInt8 = 2) async {
        var out = Data([0x80 | kind])
        switch body.count {
        case ..<126: out.append(UInt8(body.count))
        case ..<65_536: out.append(contentsOf: [126, UInt8(body.count >> 8), UInt8(body.count & 255)])
        default:
            out.append(127)
            withUnsafeBytes(of: UInt64(body.count).bigEndian) { out.append(contentsOf: $0) }
        }
        await put(out + body)
    }

    private func put(_ data: Data) async {
        await withCheckedContinuation { go in
            link.send(content: data, completion: .contentProcessed { _ in go.resume() })
        }
    }

    /// 까닭을 말하고, 저쪽이 듣고 닫을 때까지 조금 기다렸다가 닫는다.
    func close(_ code: UInt16) async {
        await write(Data([UInt8(code >> 8), UInt8(code & 255)]), kind: 8)
        Task {
            try? await Task.sleep(for: .milliseconds(300))
            cut()
        }
        while (try? await fill()) != nil {}
        cut()
    }

    /// 말없이 끊는다. 이미 넘긴 것은 나간다.
    nonisolated func cut() { link.cancel() }

    /// 보내던 것도 버리고 끊는다. 망이 갑자기 사라진 것과 같다.
    nonisolated func smash() { link.forceCancel() }
}

/// 127.0.0.1 에만 여는 시험용 서버.
final class Server: Sendable {
    typealias Serve = @Sendable (Socket, Socket.Head) async throws -> Void

    let port: UInt16
    private let listener: NWListener
    private let hand: Hand
    private final class Hand: Sendable { let serve = Mutex<Serve?>(nil) }

    /// 붙는 것마다 이렇게 맡는다.
    func serve(_ how: @escaping Serve) { hand.serve.withLock { $0 = how } }

    init(port: UInt16 = 0) async throws {
        let how = NWParameters.tcp
        how.allowLocalEndpointReuse = true
        (how.defaultProtocolStack.transportProtocol as? NWProtocolTCP.Options)?.noDelay = true
        how.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: port)!)
        let listener = try NWListener(using: how)
        let hand = Hand()
        (self.listener, self.hand) = (listener, hand)
        listener.newConnectionHandler = { link in
            Task {
                let socket = Socket(link)
                do { try await hand.serve.withLock { $0 }?(socket, socket.head()) } catch { socket.cut() }
            }
        }
        self.port = try await withCheckedThrowingContinuation { go in
            listener.stateUpdateHandler = { state in
                switch state {
                case .ready:
                    listener.stateUpdateHandler = nil
                    go.resume(returning: listener.port!.rawValue)
                case .failed(let error):
                    listener.stateUpdateHandler = nil
                    go.resume(throwing: error)
                default: break
                }
            }
            listener.start(queue: DispatchQueue(label: "test.server"))
        }
    }

    func stop() { listener.cancel() }
}
