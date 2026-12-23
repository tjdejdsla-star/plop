import Foundation
import PlopData
import Synchronization

/// 그 Mac 의 화면: 형편을 묻고, 길을 열고, 클립보드를 주고받는다.
extension Plop {
    public func screen() async throws(Fault) -> ScreenState { try await wire.ask(API.screen) }

    /// 화면까지 길을 연다. 여기로는 바이트만 오가고, 로그인은 화면이 Mac 과 직접 한다.
    public func openScreen() async -> Result<ScreenRoad, ScreenNo> {
        let transport = wire.transport
        do {
            let reply = try await transport.send(API.openScreen.call)
            guard let json = JSON(reading: reply.body) else { return .failure(reply.status == 404 ? .notHere : .fault(.garbled)) }
            if reply.status == 403 { return .failure(.notAllowed) }
            if reply.status == 404 { return .failure(.notHere) }
            guard let answer = API.openScreen.read(json) else { return .failure(.fault(.garbled)) }
            let id = try answer.get()
            let flow = try await transport.open(API.watch(screen: id))
            guard flow.status == 200 else { return .failure(.fault(.away)) }
            return .success(ScreenRoad(id, transport, flow.chunks))
        } catch let no as ScreenNo {
            return .failure(no)
        } catch {
            return .failure(.fault(Fault(error)))
        }
    }

    public func copied(on road: ScreenRoad) async throws(Fault) -> String { try await wire.ask(API.copied(screen: road.id)) }
    public func copy(_ text: String, on road: ScreenRoad) async -> Bool { (try? await wire.tell(API.copy(screen: road.id, text))) != nil }

    // MARK: 그 Mac 의 앱에서

    public func screenHere() async throws(Fault) -> ScreenState { try await wire.ask(API.screenHere) }
    public func stopScreen() { Task { [wire] in _ = try? await wire.tell(API.stopScreen) } }
    /// 그 폰이 화면을 볼 수 있게 둘지. 끄면 보고 있던 것도 바로 끊긴다. 되지 않았으면 false.
    public func setScreen(_ isOn: Bool, for phone: String) async -> Bool { (try? await wire.tell(API.watching(phone: phone, isOn))) != nil }
    /// 중계를 거쳐 밖에서도 열지.
    public func setFarScreen(_ isOn: Bool) async -> Bool { (try? await wire.tell(API.farScreen(isOn))) != nil }
    public func tellsMacAsks() async -> Bool? { try? await wire.ask(API.tellsMacAsks) }
    public func setMacAsks(_ isOn: Bool) async -> Bool { (try? await wire.tell(API.tellMacAsks(isOn))) != nil }
    public func openSharingPane() { Task { [wire] in _ = try? await wire.tell(API.sharingPane) } }
}

/// 화면 공유까지 이어진 길. 보내는 것은 모아서 차례를 적어 보내고, 오는 것은 도막의 길이를 떼고 준다.
public nonisolated final class ScreenRoad: Sendable {
    public let id: String
    public let chunks: AsyncThrowingStream<Data, any Error>
    private let transport: any Transport
    private let waiting = Mutex(Data())
    private let bell: AsyncStream<Void>.Continuation
    private let hand: Mutex<Task<Void, Never>?> = Mutex(nil)

    /// 한 번에 싣는 크기와, 답을 기다리지 않고 먼저 보내 두는 수
    private static let load = 45_000
    private static let ahead = 4

    init(_ id: String, _ transport: any Transport, _ raw: AsyncThrowingStream<Data, any Error>) {
        self.id = id
        self.transport = transport
        let frames = Frames(raw)
        chunks = AsyncThrowingStream { try await frames.next() }
        let (bells, bell) = AsyncStream.makeStream(of: Void.self, bufferingPolicy: .bufferingNewest(1))
        self.bell = bell
        let going = Task { [weak self] in
            await withTaskGroup(of: Bool.self) { group in
                var (turn, flying) = (0, 0)
                for await _ in bells {
                    // 손가락이 움직이는 동안의 것을 조금 모은다
                    try? await Task.sleep(for: .milliseconds(6))
                    while let piece = self?.take() {
                        if flying == Self.ahead {
                            guard await group.next() == true else { return }
                            flying -= 1
                        }
                        let call = API.type(screen: id, turn: turn, piece)
                        group.addTask { (try? await transport.send(call))?.status == 200 }
                        (turn, flying) = (turn + 1, flying + 1)
                    }
                }
            }
        }
        hand.withLock { $0 = going }
    }

    deinit { close() }

    public func send(_ data: Data) {
        waiting.withLock { $0 += data }
        bell.yield()
    }

    private func take() -> Data? {
        waiting.withLock { all in
            guard !all.isEmpty else { return nil }
            let piece = Data(all.prefix(Self.load))
            all = Data(all.dropFirst(Self.load))
            return piece
        }
    }

    public func close() {
        guard let going = hand.withLock({ $0.take() }) else { return }
        bell.finish()
        going.cancel()
        Task { [transport, id] in _ = try? await transport.send(API.close(screen: id)) }
    }

    /// [길이 네 바이트][내용]… 길이 0 은 살아 있다는 표시라 버린다.
    private actor Frames {
        private var chunks: AsyncThrowingStream<Data, any Error>.Iterator
        private var rest = Data()

        init(_ raw: AsyncThrowingStream<Data, any Error>) { chunks = raw.makeAsyncIterator() }

        func next() async throws -> Data? {
            while true {
                if let piece = cut() { return piece }
                var from = chunks
                let more = try await from.next(isolation: self)
                chunks = from
                guard let more else { return nil }
                rest += more
            }
        }

        /// 온전히 온 도막을 모두 이어서. 아직 없으면 nil.
        private func cut() -> Data? {
            var (out, at) = (Data(), rest.startIndex)
            while rest.endIndex - at >= 4 {
                let size = rest[at..<at + 4].reduce(0) { $0 << 8 | Int($1) }
                guard rest.endIndex - at - 4 >= size else { break }
                out += rest[at + 4..<at + 4 + size]
                at += 4 + size
            }
            rest = Data(rest[at...])
            return out.isEmpty ? nil : out
        }
    }
}
