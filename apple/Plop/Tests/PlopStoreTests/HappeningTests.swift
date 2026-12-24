import Foundation
import PlopData
import Testing
@testable import PlopStore

@Suite struct HappeningTests {
    private let one: JSON = ["id": 1, "done_id": 11, "title": "표 만들기", "took": 40]
    private let two: JSON = ["id": 2, "done_id": 12, "title": "가격표에 날짜 넣고 색 다시 고르기, 그리고 그림 크기까지 맞추기", "took": 9]

    @Test func a_finished_job_is_said_once_and_leads_to_its_result() async throws {
        let (plop, fake) = try await joined(["done": [one]])
        #expect(plop.happened == nil)
        fake.push(["done": [two, one]])
        try await until("새 결과를 말한다") { plop.happened != nil }
        let said = try #require(plop.happened)
        #expect(said.way == .result(2) && said.level == 4)
        #expect(said.words.hasPrefix("끝났어요 · 가격표에") && said.words.count == 30)
        fake.push(["worker": "paused"])
        try await until("다른 소식이 온다") { plop.work.isPaused }
        #expect(plop.happened?.id == said.id)
    }

    @Test func the_most_urgent_of_many_is_the_one_that_is_said() async throws {
        let (plop, fake) = try await joined(["done": [one], "jobs": [["id": 3, "title": "보내기", "status": "running"]]])
        fake.push(["done": [two, one], "jobs": [["id": 3, "title": "보내기", "status": "failed"]]])
        try await until("멈춘 것을 말한다") { plop.happened != nil }
        #expect(plop.happened?.way == .job(3) && plop.happened?.level == 3)
    }

    @Test func quiet_news_and_questions_are_not_said() async throws {
        let (plop, fake) = try await joined([:])
        fake.push(["msgs": [
            ["id": 1, "agent": "a", "from": "agent", "text": "조용한 소식", "quiet": true],
            ["id": 2, "agent": "a", "from": "agent", "text": "골라 줘", "waiting": true],
            ["id": 3, "agent": "a", "from": "agent", "text": "적어 두기만", "level": 5],
        ]])
        try await until("소식이 온다") { plop.work.news.count == 3 }
        #expect(plop.happened == nil)
        fake.push(["msgs": [["id": 4, "agent": "a", "who": "도우미", "from": "agent", "text": "표를 다 만들었어요\n자세한 것은 아래"]]])
        try await until("말한다") { plop.happened != nil }
        #expect(plop.happened?.words == "도우미 · 표를 다 만들었어요" && plop.happened?.way == .news)
    }

    @Test func a_new_limit_is_said_with_its_short_words() async throws {
        let (plop, fake) = try await joined([:])
        fake.push(["limit": ["key": "claude-5h", "text": "Claude 를 다 썼어요. 3시에 풀려요", "short": "Claude 를 다 썼어요", "level": "stop"]])
        try await until("한도를 말한다") { plop.happened != nil }
        #expect(plop.happened?.words == "Claude 를 다 썼어요" && plop.happened?.level == 2 && plop.happened?.way == .usage)
    }
}
