import Foundation
import PlopData

/// 본체의 소식을 늘 열어 두고, 달라진 것만 가게에 전한다. 끊기면 스스로 다시 잇는다.
actor Live {
    /// 가게가 듣는 소식.
    enum Event: Sendable {
        /// 줄이 열렸다. 지금의 모든 것은 곧 온다.
        case opened
        /// 이어졌다. 지금의 모든 것과, 앞에 알던 것에서 달라진 칸.
        case joined(World, Set<String>)
        /// 그 뒤로 달라진 것.
        case world(World, Set<String>)
        case stream(PlopData.Stream)
        case route(Route)
        case ring(Ring)
        /// 작업실의 줄이 달라졌다.
        case bench
        case lost(Plop.Reach)
    }

    private let transport: any Transport
    private let tell: @MainActor (Event) -> Void
    private let save: @Sendable ([String: JSON]) -> Void
    private var raw: Raw
    private var run: Task<Void, Never>?
    private var nap: Task<Void, any Error>?
    private var failures = 0
    private var heard = ContinuousClock.now
    private var hasFallenBack = false

    /// 본체는 25초마다 숨소리를 보낸다. 이만큼 조용하면 끊긴 것이다.
    private static let silence = Duration.seconds(60)

    init(
        _ transport: any Transport, from raw: Raw, save: @escaping @Sendable ([String: JSON]) -> Void,
        tell: @escaping @MainActor (Event) -> Void
    ) {
        self.transport = transport
        self.raw = raw
        self.save = save
        self.tell = tell
    }

    /// 이어져 있지 않으면 기다리지 말고 지금 잇는다. `afresh` 면 있던 줄도 버린다(네트워크가 바뀌었을 때).
    func start(afresh: Bool = false) {
        failures = 0
        nap?.cancel()
        // 앞 앱에 가려진 동안 줄이 말없이 죽었을 수 있다. 숨소리를 한 번 놓쳤으면 새로 잇는다
        guard run == nil || afresh || ContinuousClock.now - heard > .seconds(30) else { return }
        run?.cancel()
        heard = .now
        run = Task { await loop() }
    }

    func stop() {
        run?.cancel()
        nap?.cancel()
        run = nil
        nap = nil
        save(raw.fields)
    }

    private func loop() async {
        while !Task.isCancelled {
            do {
                try await listen()
            } catch {
                guard !Task.isCancelled else { return }
                await lost(Fault(error))
            }
            guard !Task.isCancelled else { return }
            await rest()
        }
    }

    private func listen() async throws {
        let flow = try await transport.open(API.events)
        guard flow.status == 200 else {
            if flow.status == 404 { try await fallBack() }
            throw flow.status == 401 ? Fault.unpaired : Fault.refused(status: flow.status, say: "")
        }
        heard = .now
        await tell(.opened)
        let reading = Task { try await read(flow.chunks) }
        let watching = Task {
            while !Task.isCancelled {
                let left = Self.silence - (ContinuousClock.now - self.heard)
                guard left > .zero else { return reading.cancel() }
                try? await Task.sleep(for: left)
            }
        }
        defer { watching.cancel() }
        try await withTaskCancellationHandler { try await reading.value } onCancel: { reading.cancel() }
        throw Fault.away
    }

    private func read(_ chunks: AsyncThrowingStream<Data, any Error>) async throws {
        var lines = SSE()
        for try await chunk in chunks {
            heard = .now
            for message in lines.feed(chunk) { await take(message) }
            try Task.checkCancellation()
        }
    }

    private func take(_ message: SSE.Message) async {
        guard let json = JSON(reading: message.data) else { return }
        switch message.name {
        case "state":
            failures = 0
            let changed = raw.replace(json.fields)
            await tell(.joined(raw.world, changed))
            save(raw.fields)
        case "part":
            var changed = Set(json["set"].fields.compactMap { key, value in raw.take(key, value) ? key : nil })
            for key in json["gone"].texts where raw.drop(key) { changed.insert(key) }
            guard !changed.isEmpty else { return }
            await tell(.world(raw.world, changed))
            save(raw.fields)
        case "talk":
            if let stream = PlopData.Stream(json) { await tell(.stream(stream)) }
        case "route":
            if let route = Route(json) { await tell(.route(route)) }
        case "workbench": await tell(.bench)
        case "notify":
            if let ring = Ring(json) { await tell(.ring(ring)) }
        default: break
        }
    }

    /// 소식을 흘려보내지 못하는 본체라면 한 번만 통째로 읽는다.
    private func fallBack() async throws {
        guard !hasFallenBack else { return }
        hasFallenBack = true
        let whole = try await Wire(transport).ask(API.state)
        let changed = raw.replace(whole.fields)
        await tell(.world(raw.world, changed))
    }

    private func lost(_ fault: Fault) async {
        failures += 1
        // 잠깐 끊긴 것은 말하지 않는다. 화면이 깜빡이기만 한다
        if fault == .unpaired { await tell(.lost(.unpaired)) } else if failures > 1 { await tell(.lost(.away)) }
    }

    private func rest() async {
        let seconds = min(15, 0.25 * pow(2, Double(max(0, failures - 1))))
        let nap = Task { try await Task.sleep(for: .seconds(seconds)) }
        self.nap = nap
        _ = await withTaskCancellationHandler { await nap.result } onCancel: { nap.cancel() }
    }
}

/// `text/event-stream` 을 덩이째 받아 소식으로 나눈다.
nonisolated struct SSE {
    struct Message: Equatable {
        var name: String
        var data: Data
    }

    private var left = Data()
    /// 줄 끝을 찾아본 데까지. 큰 소식이 여러 덩이로 올 때 처음부터 다시 훑지 않는다.
    private var seen = 0
    private var name = ""
    private var data = Data()

    mutating func feed(_ chunk: Data) -> [Message] {
        left.append(chunk)
        var out: [Message] = []
        var start = 0
        left.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
            guard let base = raw.baseAddress else { return }
            var from = seen
            while from < raw.count, let hit = memchr(base + from, 0x0A, raw.count - from) {
                let end = base.distance(to: UnsafeRawPointer(hit))
                let line = UnsafeRawBufferPointer(rebasing: raw[start..<(end > start && raw[end - 1] == 0x0D ? end - 1 : end)])
                if let message = take(line) { out.append(message) }
                start = end + 1
                from = start
            }
        }
        left = start == 0 ? left : Data(left.suffix(from: left.startIndex + start))
        seen = left.count
        return out
    }

    private mutating func take(_ line: UnsafeRawBufferPointer) -> Message? {
        if line.isEmpty {
            defer {
                name = ""
                data = Data()
            }
            return data.isEmpty ? nil : Message(name: name.isEmpty ? "message" : name, data: data)
        }
        guard let colon = line.firstIndex(of: 0x3A), colon > 0 else { return nil }
        var value = line[(colon + 1)...]
        if value.first == 0x20 { value = value.dropFirst() }
        switch String(decoding: line[..<colon], as: UTF8.self) {
        case "event": name = String(decoding: value, as: UTF8.self)
        case "data":
            if !data.isEmpty { data.append(0x0A) }
            data.append(contentsOf: value)
        default: break
        }
        return nil
    }
}

/// 본체가 지금 알리라고 한 것.
public nonisolated struct Ring: Readable {
    public enum Kind: Sendable, Hashable { case ask, done, failed, news, clear, other(String) }
    public var kind: Kind
    public var title: String
    public var text: String
    /// 이것으로 거두거나 덮어쓴다.
    public var names: [String]
    public var thread: Int?
    public var job: Int?

    public init?(_ json: JSON) {
        guard let said = json["kind"].text else { return nil }
        kind =
            switch said {
            case "ask": .ask
            case "done": .done
            case "failed": .failed
            case "msg", "news": .news
            case "clear": .clear
            default: .other(said)
            }
        title = json["title"].line ?? "plop"
        text = json["text"].text.flatMap(Plain.text) ?? ""
        let extra = json["extra"].on ? json["extra"] : json
        names = extra["nids"].texts + [extra["nid"].text].compactMap(\.self)
        thread = extra["thread"].ref
        job = extra["job"].ref ?? (["done", "failed"].contains(said) ? extra["id"].int : nil)
    }
}
