import Foundation
import PlopData
import Testing
@testable import PlopLink

private let binary = ProcessInfo.processInfo.environment["PLOP_CORE"]

/// 진짜 본체(windows/core)와 이어 본다. 지은 plop-core 의 자리를 주어야 돈다. 자료는 빈 임시 폴더에, 중계는 시험용으로.
///
///     PLOP_CORE=…/release/plop-core swift test --package-path Plop --filter LiveTests
///     TEST_RUNNER_PLOP_CORE=…/release/plop-core tools/build.sh test PlopLinkTests/LiveTests
@Suite(.serialized, .enabled(if: binary != nil), .timeLimit(.minutes(4))) struct LiveTests {
    @Test func the_real_computer_pairs_answers_and_streams_over_wifi() async throws {
        let core = try await Core()
        defer { core.stop() }
        let link = try await core.pair()
        #expect(await link.state == .connected(.relay))
        // 본체는 짝이 생긴 뒤에야 같은 Wi-Fi 의 문을 연다
        await link.wake()
        core.weather.find(core.lan)
        try await link.becomes(.connected(.wifi))
        #expect(try await link.send(Call(.get, "/health")).status == 200)
        let reply = try await link.send(Call(.get, "/state"))
        #expect(reply.status == 200)
        #expect(try JSONSerialization.jsonObject(with: reply.body) is [String: Any])

        // 컴퓨터가 아는 이 폰의 번호와 이름
        let devices = try await link.send(Call(.get, "/link/devices")).text
        #expect(devices.contains(await link.computer.device) && devices.contains("시험 폰"))

        let flow = try await link.open(Call(.get, "/events?part=1"))
        var events = flow.chunks.makeAsyncIterator()
        let first = String(decoding: try await events.next() ?? Data(), as: UTF8.self)
        #expect(first.hasPrefix("event: state\n") && first.hasSuffix("\n\n"))

        // 안쪽 주소는 폰이 막고, 막지 않아도 컴퓨터가 막는다
        let line = try await link.keeper.line()
        let inside = try await line.ask(Call(.get, "/internal/link"), whole: true)
        #expect(inside.status == 403 || inside.status == 404, "\(inside.status)")
        #expect(try await link.send(Call(.get, "/nowhere")).status == 404)
        await link.sleep()
    }

    @Test func the_real_computer_forgets_and_refuses() async throws {
        let core = try await Core()
        defer { core.stop() }
        let qr = try await core.qr()
        let link = try await core.pair(qr)
        await #expect(throws: Trouble.expired) {
            try await LinkTransport.pair(Ticket(qr), as: phone, vault: Pocket(), pace: .quick, senses: core.weather.senses)
        }
        await link.wake()
        _ = try await core.ask("POST", "/internal/link/forget", ["id": await link.computer.device])
        try await link.becomes(.apart(.forgotten))
        await #expect(throws: Fault.unpaired) { try await link.send(Call(.get, "/state")) }
        await link.sleep()
    }

    @Test func the_real_computer_is_reached_through_the_relay_and_then_over_wifi() async throws {
        let core = try await Core()
        defer { core.stop() }
        let link = try await core.pair()
        await link.wake()
        let name = try core.file(30 << 20)
        let events = try await link.open(Call(.get, "/events?part=1"))
        var news = events.chunks.makeAsyncIterator()
        #expect(try await news.next() != nil)
        let film = try await link.open(Call(.get, name))
        var (reader, got) = (film.chunks.makeAsyncIterator(), Data())
        got += try await reader.next() ?? Data()
        core.weather.find(core.lan)
        try await link.becomes(.connected(.wifi))
        while let piece = try await reader.next() { got += piece }
        #expect(got == core.last, "갈아타는 사이 받던 파일이 온전하다")
        #expect(String(decoding: try await news.next() ?? Data(), as: UTF8.self).hasPrefix("event: state\n"))
        await link.sleep()
    }

    @Test func the_real_computer_seals_a_note_this_phone_opens() async throws {
        let core = try await Core()
        defer { core.stop() }
        let link = try await core.pair()
        try await link.pushOn(Data(repeating: 0xAB, count: 32), sandbox: true)
        let sent = try await core.ask("POST", "/internal/link/test", [:])
        #expect(sent["sent"] as? Int == 1)
        let note = try #require(core.relay.my.withLock { $0.notes.last })
        let opened = Sealed.open(["e": note["c"] ?? ""], with: core.vault)
        let id = await link.computer.id
        #expect(opened.title == "plop" && opened.body.contains("시험") && opened.computer == id)
        try await link.unpair()
        #expect(core.vault.all().isEmpty && core.relay.my.withLock { $0.boxes.isEmpty })
        let left = try await core.ask("GET", "/internal/link", nil)["devices"] as? [[String: Any]]
        #expect(left?.first?["push"] as? Bool == false)
    }

    @Test func how_fast_it_is() async throws {
        let core = try await Core()
        defer { core.stop() }
        let link = try await core.pair()
        await link.wake()
        core.weather.find(core.lan)
        try await link.becomes(.connected(.wifi))
        await link.sleep()
        var computer = await link.computer
        for (road, spots) in [("Wi-Fi", [try #require(Spot("127.0.0.1:\(core.lan)"))]), ("중계", [])] {
            computer.spots = spots
            var times: [Duration] = []
            for _ in 0..<20 {
                let start = ContinuousClock.now
                let line = try await Dialer(phone: phone, pace: Pace()).race(computer, word: nil, on: Ground()).get()
                times.append(.now - start)
                #expect(line.way == (spots.isEmpty ? .relay : .wifi))
                await line.close()
            }
            print("재기 \(road): 잇기 가운데 값 \(times.sorted()[10]), 가장 긴 것 \(times.max()!)")

            let body = Data(repeating: 65, count: 64 << 20)
            let fast = LinkTransport(computer, as: phone, vault: core.vault, pace: Pace(), senses: core.weather.senses)
            var start = ContinuousClock.now
            for _ in 0..<200 { _ = try await fast.send(Call(.get, "/health")) }
            print("재기 \(road): 작은 요청 하나 \((.now - start) / 200)")

            start = .now
            #expect(try await fast.send(Call(.post, "/link/devices/none/forget", body: body)).status >= 400)
            print("재기 \(road): 올리기 \(rate(body.count, .now - start))MB/s")

            let name = try core.file(200 << 20)
            start = .now
            var got = 0
            for try await piece in try await fast.open(Call(.get, name)).chunks { got += piece.count }
            #expect(got == 200 << 20)
            print("재기 \(road): 받기 \(rate(got, .now - start))MB/s")
            await fast.sleep()
        }
    }

    private func rate(_ size: Int, _ time: Duration) -> Int { Int(Double(size) / 1e6 / (time / .seconds(1))) }
}

/// 빈 자료로 켠 본체 하나. 지금 쓰는 plop 의 자리(8787, 47821)와 진짜 중계에는 닿지 않는다.
private final class Core: @unchecked Sendable {
    let relay: FakeRelay
    let vault = Pocket()
    let weather: Weather
    let lan: UInt16
    private(set) var last = Data()
    private let port: UInt16
    private let home: URL
    private let process = Process()

    init() async throws {
        relay = try await FakeRelay()
        var ground = Ground()
        (ground.home, ground.tunnel) = (false, false)  // 본체가 알려 주는 이 Mac 의 진짜 주소는 두드리지 않는다
        weather = Weather(ground)
        (port, lan) = (try await Self.free(), try await Self.free())
        home = URL.temporaryDirectory.appending(path: "plop-link-\(UUID().uuidString)")
        let data = home.appending(path: "data")
        try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: home.appending(path: "work"), withIntermediateDirectories: true)
        let link: [String: Any] = [
            "relay": "http://127.0.0.1:\(relay.port)", "lan_port": Int(lan), "lan_bind": "127.0.0.1", "bonjour": false, "name": "시험 컴퓨터",
        ]
        try JSONSerialization.data(withJSONObject: ["lang": "ko", "link": link]).write(to: data.appending(path: "config.json"))
        process.executableURL = URL(filePath: binary ?? "")
        process.environment = [
            "HOME": home.path, "PATH": "/usr/bin:/bin", "TMPDIR": home.path, "PLOP_DATA": data.path, "PLOP_WORK_DIR": home.appending(path: "work").path,
            "PLOP_SERVER_PORT": "\(port)", "PLOP_SIGNALS": "0",
        ]
        let log = home.appending(path: "core.log")
        FileManager.default.createFile(atPath: log.path, contents: nil)
        process.standardOutput = try FileHandle(forWritingTo: log)
        process.standardError = process.standardOutput
        try process.run()
        try await wait(.seconds(15), "본체") { (try? await self.ask("GET", "/health", nil)) != nil }
    }

    func stop() {
        process.terminate()
        process.waitUntilExit()
        try? FileManager.default.removeItem(at: home)
    }

    private static func free() async throws -> UInt16 {
        let server = try await Server()
        defer { server.stop() }
        return server.port
    }

    /// 본체의 화면이 하는 요청.
    func ask(_ method: String, _ path: String, _ body: [String: Any]?) async throws -> [String: Any] {
        var request = URLRequest(url: URL(string: "http://127.0.0.1:\(port)\(path)")!)
        request.httpMethod = method
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try body.map { try JSONSerialization.data(withJSONObject: $0) }
        let (data, answer) = try await URLSession.shared.data(for: request)
        #expect((answer as? HTTPURLResponse)?.statusCode == 200, "\(path): \(String(decoding: data.prefix(300), as: UTF8.self))")
        return try JSONSerialization.jsonObject(with: data) as? [String: Any] ?? [:]
    }

    /// 새 QR. 적힌 주소는 이 Mac 의 진짜 주소라 뺀다.
    func qr() async throws -> String {
        let pairing = try await ask("POST", "/internal/link/pair", [:])["pairing"] as? [String: Any]
        let qr = try #require(pairing?["qr"] as? String)
        #expect(qr.removingPercentEncoding?.contains("&u=http://127.0.0.1:\(relay.port)&") == true, "진짜 중계가 적혀 있다")
        // 본체는 짝이 있거나 QR 을 연 동안에만 중계에 붙는다
        try await wait(.seconds(10), "본체가 중계에 붙기") { self.relay.my.withLock { !$0.hosts.isEmpty } }
        return qr.split(separator: "&").filter { !$0.hasPrefix("l=") }.joined(separator: "&")
    }

    func pair() async throws -> LinkTransport { try await pair(qr()) }

    func pair(_ qr: String) async throws -> LinkTransport {
        try await LinkTransport.pair(Ticket(qr), as: phone, vault: vault, pace: .quick, senses: weather.senses)
    }

    /// 폰이 받아 갈 큰 파일을 본체의 첨부 자리에 둔다.
    func file(_ size: Int) throws -> String {
        last = noise(1 << 20)
        while last.count < size { last += last.prefix(size - last.count) }
        let day = home.appending(path: "work/작업실/첨부/2026-12-23")
        try FileManager.default.createDirectory(at: day, withIntermediateDirectories: true)
        try last.write(to: day.appending(path: "120000-1.mp4"))
        return "/att/2026-12-23/120000-1.mp4"
    }
}
