import PlopData
import Testing
@testable import PlopStore

@MainActor struct TourTests {
    @Test func the_tour_speaks_english() async throws {
        let away = Plop.sampleTransport(in: "en")
        for path in ["/state", "/workbench", "/inbox", "/threads/11", "/threads/12", "/projects/cards", "/memos"] {
            let reply = try await away.send(Call(.get, path))
            let text = String(decoding: reply.body, as: UTF8.self)
            #expect(!text.contains { ("가"..."힣").contains($0) }, "\(path): \(text.prefix(200))")
        }
    }

    @Test func the_tour_opens_with_a_day_already_in_it() async throws {
        let plop = try #require(Computers.tour().plop)
        for _ in 0..<100 where plop.work.turns.isEmpty { try await Task.sleep(for: .milliseconds(20)) }
        #expect(!plop.work.turns.isEmpty)
    }
}
