import Foundation
import ImageIO
import PlopData
import PlopLink
import PlopStore
import Testing
@testable import PlopScreens

private let ticket = "plop://pair#v=1&k=\(String(repeating: "A", count: 43))&r=\(String(repeating: "a", count: 26))&t=\(String(repeating: "b", count: 22))&u=https://relay.example&n=%EC%A7%91%20Mac"

@Test func addresses_from_outside_become_places_or_words() throws {
    func knock(_ text: String) -> Knock? { URL(string: text).flatMap { Knock($0) } }
    #expect(knock("plop://thread/12") == .place(.thread(12)))
    #expect(knock("plop://quick?text=%EC%9A%B0%EC%9C%A0") == .write("우유"))
    #expect(knock("plop://write") == .write(""))
    #expect(knock("plop://quick?text=a%00b%0Ac") == .write("ab\nc"))
    #expect(knock("plop://open?tab=ask") == .place(.turns))
    #expect(knock("plop://pair") == .place(.pair))
    #expect(knock("https://thread/12") == nil)
    #expect(knock("plop://nowhere") == nil)
    guard case .pair(let read) = knock(ticket) else { Issue.record("표로 읽지 못했다"); return }
    #expect(read.name == "집 Mac")
    guard case .torn = knock("plop://pair#v=1&k=short") else { Issue.record("망가진 표를 받아들였다"); return }
}

@Test func a_pressed_notice_goes_to_where_it_happened() {
    #expect(Knock(notice: ["open": "ask:7", "threadID": 3]) == .place(.turns))
    #expect(Knock(notice: ["open": "thread:12"]) == .place(.thread(12)))
    #expect(Knock(notice: ["open": "done:90", "jobID": 38]) == .place(.result(38)))
    #expect(Knock(notice: ["open": "done:90", "threadID": "5"]) == .place(.thread(5)))
    #expect(Knock(notice: ["open": "settings:keys"]) == .place(.settings(.keys)))
    #expect(Knock(notice: ["open": "compose"]) == .write(""))
    #expect(Knock(notice: ["jobID": 4]) == .place(.result(4)))
    #expect(Knock(notice: [:]) == nil)
}

@Test func a_new_thread_is_replaced_by_the_thread_it_became() {
    let paths = Paths(.newThread())
    paths.go(.thread(9))
    #expect(paths[.home] == [.thread(9)])
}

@Test func opening_an_open_screen_goes_back_to_it() {
    let paths = Paths()
    for place in [Place.turns, .thread(3), .result(8)] { paths.go(place) }
    paths.go(.thread(3))
    #expect(paths[.home] == [.turns, .thread(3)])
    paths.go(.thread(3, at: "talk:5"))
    #expect(paths[.home] == [.turns, .thread(3, at: "talk:5")])
    paths.go(.bench)
    #expect(paths.tab == .bench)
    #expect(paths[.home].count == 2)
}

@Test func what_came_from_outside_is_the_only_open_screen() {
    let paths = Paths()
    for place in [Place.turns, .thread(3)] { paths.go(place) }
    paths.land(.thread(9))
    #expect(paths[.home] == [.thread(9)])
    paths.land(.thread(9, at: "talk:5"))
    #expect(paths[.home] == [.thread(9, at: "talk:5")])
    paths.land(.memo(4))
    #expect(paths.tab == .memos && paths[.memos] == [.memo(4)])
    paths.land(.auto(.bookings))
    #expect(paths.extra == .auto(.bookings) && paths[.memos].isEmpty)
    // 뒤로 가면 프로젝트 목록이 나온다
    paths.stand(.room("여행"))
    #expect(paths.tab == .projects && paths.extra == nil && paths[.projects] == [.room("여행")])
}

@Test func a_project_that_was_looked_for_leaves_no_search_behind() {
    let paths = Paths()
    for place in [Place.turns, .search] { paths.go(place) }
    paths.stand(.room("여행"))
    #expect(paths[.home] == [.turns] && paths[.projects] == [.room("여행")])
    // 목록은 들어간 프로젝트를 펼쳐 둔다. 같은 이름으로 다시 들어가면 다시 굴린다
    let first = paths.entered
    #expect(first?.room == "여행")
    paths.stand(.room("여행"))
    #expect(paths.entered?.room == "여행" && paths.entered != first)
}

@Test func every_screen_that_comes_or_goes_is_one_step() {
    let paths = Paths()
    var steps = [paths.step]
    for act in [{ paths.go(.turns) }, { paths.go(.thread(3)) }, { paths.back() }, { paths.go(.memos) }] {
        act()
        #expect(paths.step != steps.last)
        steps.append(paths.step)
    }
    // 같은 화면에서 읽던 자리만 바뀐 것은 걸음이 아니다
    paths.go(.memo(4))
    let here = paths.step
    paths.go(.memo(4))
    #expect(paths.step == here)
}

@Test func the_last_seen_place_comes_back_for_that_computer_only() throws {
    let name = "phone-\(UUID().uuidString)"
    let kept = try #require(UserDefaults(suiteName: name))
    defer { kept.removePersistentDomain(forName: name) }
    let paths = Paths(keeping: kept, of: "a")
    paths.go(.memos)
    paths.go(.memo(4))
    let again = Paths(keeping: kept, of: "a")
    #expect(again.tab == .memos)
    #expect(again[.memos] == [.memo(4)])
    #expect(Paths(keeping: kept, of: "b").tab == .home)
}

@Test func a_drawn_qr_reads_back() throws {
    let picture = try #require(QR.draw(ticket))
    let data = NSMutableData()
    let file = try #require(CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil))
    CGImageDestinationAddImage(file, picture, nil)
    #expect(CGImageDestinationFinalize(file))
    #expect(QR.read(data as Data) == ticket)
    #expect(QR.read(Data("글".utf8)) == nil)
}

@Test func a_scanned_code_asks_before_it_connects() {
    let pairer = Pairer(Links(around: Computers(keeping: nil) { _ in nil }))
    pairer.read("https://example.com")
    guard case .fail(_, nil) = pairer.step else { Issue.record("plop 의 것이 아닌 QR 을 받아들였다"); return }
    pairer.read("읽어 줘 \(ticket)")
    guard case .ask(let asked) = pairer.step else { Issue.record("묻지 않았다"); return }
    #expect(asked.name == "집 Mac")
    #expect(pairer.links.computers.all.isEmpty)
}

private struct Laid: Kindred {
    let laid: [String]
    func tickets() -> [Ticket] { laid.compactMap { try? Ticket($0) } }
}

@Test func my_own_computer_is_joined_without_asking_and_a_stale_word_is_put_aside() async throws {
    // 새로 짝지을 수 없는 길이라 컴퓨터가 "묵은 표" 라고 답하는 것과 같다
    let pairer = Pairer(Links(around: Computers(keeping: nil) { _ in nil }), family: Laid(laid: [ticket]))
    let looking = Task { await pairer.seek() }
    defer { looking.cancel() }
    var seen: Set<Pairer.Step> = []
    for _ in 0..<200 where !(seen.count > 1 && pairer.step == .find) {
        seen.insert(pairer.step)
        await Task.yield()
        try await Task.sleep(for: .milliseconds(5))
    }
    #expect(pairer.step == .find && pairer.mine.isEmpty)
    #expect(pairer.links.computers.all.isEmpty)
}

@Test func two_computers_of_mine_are_shown_to_choose_from() async throws {
    let other = ticket.replacingOccurrences(of: "n=", with: "n=%EB%91%98%EC%A7%B8%20")
    let pairer = Pairer(Links(around: Computers(keeping: nil) { _ in nil }), family: Laid(laid: [ticket, other]))
    let looking = Task { await pairer.seek() }
    defer { looking.cancel() }
    for _ in 0..<200 where pairer.mine.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
    #expect(pairer.mine.count == 2 && pairer.step == .find)
    pairer.join(mine: pairer.mine[0])
    pairer.rest()
    #expect(pairer.step == .find)
}

@Test func a_big_place_from_the_drawer_stands_instead_of_being_pushed() {
    let paths = Paths()
    paths.go(.thread(3))
    paths.stand(.made)
    #expect(paths.extra == .made)
    #expect(paths[paths.tab].isEmpty)
    paths.go(.thread(4))
    paths.go(.made)
    #expect(paths[paths.tab].isEmpty)
    #expect(paths.extra == .made)
    paths.tab = .bench
    #expect(paths.extra == nil)
}
