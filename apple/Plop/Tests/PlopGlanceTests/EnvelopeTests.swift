import CryptoKit
import Foundation
import Testing
import UserNotifications
@testable import PlopGlance
@testable import PlopLink

@Suite struct EnvelopeTests {
    private let key = SymmetricKey(size: .bits256)

    @Test func a_sealed_question_gets_its_words_buttons_and_place() throws {
        let content = try filled(#"{"title":"설치해도 될까요?","body":"예약 화면","data":{"category":"HUB_ASK","category2":"HUB_ASK_TWO","askID":4,"threadID":3,"sound":"plop-n1.caf"}}"#)
        #expect(content.title == "설치해도 될까요?" && content.body == "예약 화면")
        #expect(content.categoryIdentifier == "HUB_ASK_TWO" && content.threadIdentifier == "thread-3" && content.sound != nil)
        #expect(content.relevanceScore == 1)
        // 단추를 누르면 이것만으로 답이 간다
        let reply = try #require(NoticeReply(.deny, content.userInfo))
        #expect(reply.call.path == "/ask/4" && reply.computer == home.id)
    }

    @Test func a_kind_this_app_does_not_know_falls_back_to_the_old_name() throws {
        #expect(try filled(#"{"title":"가","body":"나","data":{"category":"HUB_ASK","category2":"HUB_SOMETHING"}}"#).categoryIdentifier == "HUB_ASK")
        #expect(try filled(#"{"title":"가","body":"나","data":{"category":"HUB_SOMETHING"}}"#).categoryIdentifier == "")
    }

    @Test func what_cannot_be_opened_says_nothing_about_itself() {
        for info: [AnyHashable: Any] in [["e": "AAAA"], [:], ["e": "AAAA", "askID": 4]] {
            let content = UNMutableNotificationContent()
            (content.title, content.body, content.userInfo) = ("속인 제목", "속인 글", info)
            Envelope(info, with: Locker([home])).fill(content)
            #expect(content.title == "plop" && content.body == Sealed.fallback.body && content.categoryIdentifier == "" && content.userInfo["askID"] == nil)
        }
    }

    private func filled(_ letter: String) throws -> UNMutableNotificationContent {
        let box = try ChaChaPoly.seal(Data(letter.utf8), using: key, authenticating: Data("plop-push/1".utf8))
        let content = UNMutableNotificationContent()
        Envelope(["e": box.combined.base64URL], with: Locker([home])).fill(content)
        return content
    }

    /// 지어낸 컴퓨터 하나.
    private var home: Computer {
        let words = "plop://pair#v=1&k=\(Data(repeating: 7, count: 32).base64URL)&r=\(String(repeating: "a", count: 26))&t=\(Data(repeating: 1, count: 16).base64URL)&u=https%3A%2F%2Frelay.example&n=Mac"
        guard let ticket = try? Ticket(words) else { fatalError("표를 읽지 못했어요") }
        var home = Computer(ticket)
        home.mail = Mail(id: "a", secret: "made-up", relay: home.relay, key: key.withUnsafeBytes { Data($0) }, token: Data(), sandbox: true)
        return home
    }
}

/// 시험용 보관함. 열쇠고리를 건드리지 않는다.
private struct Locker: Vault {
    let kept: [Computer]
    init(_ kept: [Computer]) { self.kept = kept }
    func all() -> [Computer] { kept }
    func save(_ computer: Computer) {}
    func remove(_ id: Computer.ID) {}
}
