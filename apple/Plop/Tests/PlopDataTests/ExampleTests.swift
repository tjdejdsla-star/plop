import Foundation
import Testing
@testable import PlopData

/// 본체가 실제로 주는 답의 보기(`Tests/Examples/cards.json`). 내용은 지어냈고 모양은 그대로다.
/// 칸을 하나라도 읽지 못하면 카드에서 말이나 단추가 조용히 사라진다. 그래서 보기마다 견준다.
private enum Examples {
    static let all: [String: JSON] = {
        let file = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().appending(path: "Examples/cards.json")
        return (try? Data(contentsOf: file)).flatMap { JSON(reading: $0) }?.fields ?? [:]
    }()

    static func names(_ head: String) -> [String] { all.keys.filter { $0.hasPrefix(head) }.sorted() }
    /// 카드 하나로 온 것과 스레드에 걸려 온 것 모두.
    static let needs: [String] = all.keys.filter { !card(all[$0] ?? .null).isNull }.sorted()
    static func card(_ json: JSON) -> JSON {
        for part in [json["need"], json["card"], json] where part["ref"].text != nil && part["acts"].isArray { return part }
        return .null
    }
}

private extension JSON {
    var isNull: Bool { self == .null }
    var isArray: Bool { if case .array = self { true } else { false } }
}

private func same(_ call: Call?, _ json: JSON) -> Bool {
    guard json["path"].text != nil else { return call == nil }
    return call?.path == json["path"].text && (call?.body.flatMap { JSON(reading: $0) } ?? [:]) == (json["body"].isNull ? [:] : json["body"])
}

@Suite struct ExampleTests {
    @Test func every_example_belongs_to_a_test_below() {
        #expect(Examples.all.count == 36)
        let known = ["카드-", "허용-", "답-", "스레드-", "받은-편지함", "결과-화면"]
        #expect(Examples.all.keys.filter { name in !known.contains { name.hasPrefix($0) } } == [])
    }

    @Test(arguments: Examples.needs) func nothing_written_on_a_card_is_lost(name: String) throws {
        let json = Examples.card(try #require(Examples.all[name]))
        let need = try #require(Need(json))
        #expect(need.ref == json["ref"].text && need.text == json["text"].line)
        #expect(need.kind.rawValue == json["kind"].text, "모르는 갈래는 확인할 것으로 읽혀 버린다")
        #expect(need.line == (json["line"].line ?? json["note"].line))
        #expect(need.sub == json["sub"].line && need.step == json["step"].line && need.effect == json["press"].line)
        #expect(need.exact?.text == json["detail"].text && need.exact.map(\.name) == json["detail_label"].line)
        #expect(need.isChoice == (json["form"].text == "choose") && need.isBatch == json["batch"].on)
        #expect(need.until == json["until"].date)
        if let job = json["job"].ref { #expect(need.job == job) }
        #expect(need.place == json["where"]["how"].line && need.placeLabel == json["where"]["label"].line)
        #expect(need.web?.absoluteString == json["where"]["url"].text)
        #expect(need.write?.hint == json["write"]["hint"].line)
        #expect(need.shows.count == json["show"].list.count)
        #expect(need.clash?.text == json["clash"]["text"].line && need.clash?.sub == json["clash"]["sub"].line)
        if json["close"].on { #expect(same(need.close?.call, json["close"]) && same(need.close?.undo, json["close"]["undo"])) }
        #expect((need.hold != nil) == json["hold"].on && same(need.hold?.undo, json["hold"]["undo"]))
    }

    @Test(arguments: Examples.needs) func every_button_keeps_its_name_place_and_what_it_calls(name: String) throws {
        let json = Examples.card(try #require(Examples.all[name]))
        let need = try #require(Need(json))
        #expect(need.acts.map(\.id) == json["acts"].list.map { $0["id"].text })
        for (act, row) in zip(need.acts, json["acts"].list) {
            #expect(act.label == row["label"].line && act.sub == row["sub"].line)
            #expect(act.isBest == row["rec"].on && act.isTucked == (row["place"].text == "more"))
            #expect(act.delay == row["call"]["body"]["after"].int)
            switch act.move {
            case .call(let call): #expect(same(call, row["call"]))
            case .write: #expect(row["open"].text == "compose")
            case .phone(let op, _, let back): #expect(op == row["phone"]["op"].text && same(back, row["phone"]["back"]))
            case .none: Issue.record("\(name) 의 \(act.label) 은 눌러도 아무 일이 없다")
            }
        }
    }

    @Test(arguments: Examples.names("스레드-").filter { $0 != "스레드-목록" }) func every_line_of_a_thread_is_read(name: String) throws {
        let json = try #require(Examples.all[name])
        let detail = try #require(Detail(json))
        #expect(detail.items.count == json["items"].list.count)
        let finishes = detail.items.compactMap { if case .result(let finish) = $0 { finish } else { nil } }
        let rows = json["items"].list.filter { $0["kind"].text == "result" }
        #expect(finishes.count == rows.count)
        for (finish, row) in zip(finishes, rows) { check(finish, row) }
    }

    @Test func the_list_of_threads_is_read() throws {
        let rows = try #require(Examples.all["스레드-목록"])["threads"].list
        #expect(!rows.isEmpty && rows.compactMap { Chat($0) }.count == rows.count)
    }

    private func check(_ finish: Finish, _ row: JSON) {
        #expect(finish.head == row["head"].line && finish.missed == row["missed"].line)
        #expect(finish.shows.count == row["show"].list.count && finish.files.count == row["files"].list.count)
        #expect(finish.preview.count == row["preview"].list.count && finish.lines.count == row["lines"].list.count)
        for (line, given) in zip(finish.lines, row["lines"].list) {
            #expect(line.state.rawValue == given["state"].text && line.text == given["text"].line && line.line == given["line"].line)
            #expect(line.acts.count == given["acts"].list.count && line.acts.allSatisfy { $0.move != .none })
        }
        #expect(finish.next.count + finish.more.count == row["next"].list.count + row["more"].list.count, "다음 할 것은 바로 보이거나 … 안에 있다")
        #expect(finish.changes.count == row["changes"].list.count && finish.checking == row["checking"].line)
        #expect((finish.process != nil) == row["process"].on && finish.process?.phases.count ?? 0 == row["process"]["phases"].list.count)
    }

    @Test func the_result_page_is_read_though_it_does_not_name_its_job() throws {
        let json = try #require(Examples.all["결과-화면-카드"])
        let finish = try #require(Finish(json, job: 2))
        check(finish, json)
        #expect(finish.job == 2 && finish.isLatest && finish.foot == json["foot"].line)
    }

    @Test(arguments: Examples.names("답-")) func an_answer_to_a_press_is_read(name: String) throws {
        let json = try #require(Examples.all[name])
        let echo = Echo(json)
        #expect(echo.line == json["say"].line && same(echo.undo, json["undo"]) && (echo.hold != nil) == json["hold"].on)
        #expect(echo.decided?.count ?? 0 == json["decided"].list.count)
    }

    @Test(arguments: Examples.names("받은-편지함")) func the_inbox_is_read(name: String) throws {
        let json = try #require(Examples.all[name])
        let inbox = try #require(Inbox(json))
        #expect(inbox.results.count == json["new"].list.count + json["new_loose"].list.count)
        #expect(inbox.news.count == json["news"].list.count)
        // 안쪽 수는 접기 전의 것을 센다
        #expect(json["me"].list.compactMap { Chat($0)?.need }.count == json["me"].list.count)
    }

    @Test func a_question_from_the_list_carries_its_card() throws {
        let json = try #require(Examples.all["허용-세-단추"])
        let ask = try #require(Ask(json))
        #expect(ask.card != nil && ask.need.acts.count == 3 && ask.need.acts.contains(where: \.isOnce))
    }
}
