import Foundation
import PlopData
import Testing
@testable import PlopLink

private let good = "plop://pair#v=1&k=\(Data(repeating: 7, count: 32).base64URL)&r=abcdefghijklmnopqrstuvwx23&t=AbCdEfGhIjKlMnOpQrStUv"
    + "&u=https%3A%2F%2Frelay.example&n=%EC%84%9C%EC%9E%AC%20%EC%BB%B4%ED%93%A8%ED%84%B0&m=book-pro&l=192.168.0.7:47821,100.80.1.2:47821,8.8.8.8:1"

@Suite struct TicketTests {
    @Test func a_ticket_is_read_whole() throws {
        let ticket = try Ticket(good)
        #expect(ticket.name == "서재 컴퓨터")
        #expect(ticket.family == "book-pro")
        #expect(ticket.key == Data(repeating: 7, count: 32))
        #expect(ticket.room == "abcdefghijklmnopqrstuvwx23")
        #expect(ticket.relay.seat(ticket.room)?.absoluteString == "wss://relay.example/v1/client/abcdefghijklmnopqrstuvwx23")
        // 밖의 주소는 두드리지 않는다
        #expect(ticket.spots.map(\.description) == ["192.168.0.7:47821", "100.80.1.2:47821"])
    }

    @Test func a_ticket_is_found_inside_other_text_and_after_a_messenger_changed_it() throws {
        #expect(try Ticket("이 링크로 이어 줘\n\(good)\n고마워").name == "서재 컴퓨터")
        #expect(try Ticket(good.replacingOccurrences(of: "#", with: "%23")).name == "서재 컴퓨터")
        #expect(try Ticket(#require(URL(string: good))).name == "서재 컴퓨터")
        #expect(try Ticket(good.replacingOccurrences(of: "plop://", with: "plop-next://")).name == "서재 컴퓨터")
    }

    @Test(arguments: ["", "https://example.com", "WIFI:S:home;;", "plop://open#v=1"])
    func something_else_is_called_not_plop(_ text: String) {
        #expect(throws: Ticket.Wrong.notPlop) { try Ticket(text) }
    }

    @Test func a_newer_ticket_asks_for_an_update() {
        #expect(throws: Ticket.Wrong.newer) { try Ticket(good.replacingOccurrences(of: "v=1", with: "v=2")) }
    }

    @Test(arguments: [
        ("&t=AbCdEfGhIjKlMnOpQrStUv", ""), ("&u=https%3A%2F%2Frelay.example", ""), ("&r=abcdefghijklmnopqrstuvwx23", "&r=ABC"),
        ("https%3A", "http%3A"), ("#v=1", "#v=x"), ("&k=BwcH", "&k="), ("relay.example", "user%40relay.example"),
    ])
    func a_torn_ticket_is_called_torn(_ from: String, _ to: String) {
        #expect(good.contains(from))
        #expect(throws: Ticket.Wrong.torn) { try Ticket(good.replacingOccurrences(of: from, with: to)) }
    }

    @Test func every_wrong_ticket_and_trouble_has_words_to_show() {
        for wrong in Ticket.Wrong.allCases { #expect(wrong.say.count > 5) }
        for trouble in Trouble.allCases { #expect(trouble.say.count > 5) }
    }

    @Test func pairing_again_keeps_the_phones_key_and_its_place_in_the_list() throws {
        let first = Computer(try Ticket(good), now: Date(timeIntervalSince1970: 1))
        let again = Computer(try Ticket(good.replacingOccurrences(of: "relay.example", with: "other.example")), known: first)
        #expect(again.id == first.id && again.secret == first.secret && again.added == first.added)
        #expect(again.relay.url.host() == "other.example")
        #expect(Computer(try Ticket(good)).secret != first.secret)
    }

    @Test func keys_do_not_show_in_descriptions() throws {
        var computer = Computer(try Ticket(good))
        computer.mail = Mail(id: "id", secret: "중계의 비밀", relay: computer.relay, key: Data(repeating: 9, count: 32), token: Data([1]), sandbox: true)
        var text = "\(computer) \(String(reflecting: computer)) \(String(describing: computer.mail))"
        dump(computer, to: &text)
        dump(Optional(computer), to: &text)
        for hidden in [computer.secret.base64EncodedString(), "중계의 비밀", "secret", "32 bytes", computer.room] { #expect(!text.contains(hidden)) }
    }

    @Test func a_computer_survives_being_written_and_read() throws {
        let computer = Computer(try Ticket(good))
        #expect(try JSONDecoder().decode(Computer.self, from: JSONEncoder().encode(computer)) == computer)
    }
}

@Suite struct GateTests {
    @Test(arguments: ["/state", "/events?part=1", "/att/2026-12-23/%EC%82%AC%EC%A7%84.png", "/a..b", "/notes?q=../x", "/internals", "/"])
    func an_ordinary_address_passes(_ path: String) { #expect(Gate.allows(path)) }

    @Test(arguments: [
        "", "state", "/internal", "/internal/link", "/Internal/x", "/%69nternal/link", "/internal?x=1", "//internal", "//example.com/x", "/a//../b",
        "/../etc", "/a/../internal/x", "/a/%2e%2e/b", "/a/%2E./b", "/./internal", "/a\\..\\b", "/a%5c..%5cb", "/a b", "/a\nb", "/a%0d%0aX: y", "/a#b", "/%zz",
    ])
    func an_inside_or_crooked_address_is_refused(_ path: String) { #expect(!Gate.allows(path)) }

    @Test(arguments: [
        ("192.168.1.2:80", true), ("10.0.0.1:1", true), ("172.16.0.1:9", true), ("172.32.0.1:9", false), ("127.0.0.1:5", true), ("100.64.0.1:5", true),
        ("100.63.0.1:5", false), ("1.1.1.1:5", false), ("192.168.1.2", false), ("192.168.1.2:0", false), ("192.168.01.2:80", false), ("192.168.1.2:99999", false),
        ("localhost:80", false), ("0x7f.0.0.1:80", false),
    ])
    func only_addresses_at_home_are_tried_directly(_ text: String, _ good: Bool) { #expect((Spot(text) != nil) == good) }
}
