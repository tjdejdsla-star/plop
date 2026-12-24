import Foundation
import Testing
@testable import PlopData

/// 설정의 뒤쪽이 읽는 것들.
@Suite struct GearShapeTests {
    @Test func a_tool_says_what_it_lets_me_do() throws {
        let page = try #require(
            ToolPage([
                "items": [
                    ["id": "bundle:maps", "kind": "mcp", "name": "maps", "from": "me", "on": true, "state": "login", "can": ["toggle": true, "delete": true]],
                    ["id": "skill:tidy", "kind": "skills", "from": "plop", "state": "install"], ["id": "x", "kind": "처음 보는 것"],
                ],
                "mcp": ["busy": true], "cards": [["ref": "add:s1"], ["ref": "gear:login"], ["id": "이름표가 없다"]],
            ]))
        #expect(page.waiting == ["s1"])
        #expect(page.tools.map(\.id) == ["bundle:maps", "skill:tidy"] && page.isLooking)
        #expect(page.tools[0].state == .signIn && page.tools[0].isMine && page.tools[0].canSwitch && page.tools[0].canDelete)
        #expect(page.tools[1].state == .absent && !page.tools[1].isMine && !page.tools[1].canDelete)
    }

    @Test func a_key_never_carries_its_value() throws {
        let row: JSON = [
            "name": "weather", "last4": "e-up", "hosts": ["api.example.com"], "ask": "always", "limit": 100, "month": ["n": 7, "tin": 20, "tout": 5],
            "value": "made-up", "recent": [["job": 3, "at": 1_760_000_000, "n": 2], ["title": "번호가 없다"]],
        ]
        let box = try #require(Keybox(["keys": [row], "can_write": false, "locked": true]))
        let key = try #require(box.keys.first)
        #expect(!String(describing: box).contains("made-up"))
        #expect(key.ask == .always && key.used == 7 && key.sent + key.got == 25 && key.loans.map(\.count) == [2])
        #expect(!box.canWrite && box.isLocked)
    }

    @Test func a_place_is_read_from_a_pasted_address() {
        #expect(Keybox.host(" https://API.example.com/v1/now ") == "api.example.com" && Keybox.host("maps.example.com") == "maps.example.com")
        #expect(Keybox.host("날씨") == nil && Keybox.host("example") == nil && Keybox.host("") == nil && Keybox.host("a b.example.com") == nil)
    }

    @Test func room_that_is_not_known_is_not_guessed() throws {
        #expect(Storage(["disk": ["free": 1]]) == nil)
        let storage = try #require(
            Storage([
                "disk": ["free": 25, "total": 100], "memory": ["free": 2, "total": 8], "battery": .null,
                "parts": [["id": "record", "label": "기록", "bytes": 9], ["id": "spare", "label": "사본", "bytes": 1, "clear": true], ["id": "크기가 없다"]],
            ]))
        #expect(storage.used == 0.75 && storage.memoryFree == 0.25 && storage.battery == nil)
        #expect(storage.parts.map(\.canClear) == [false, true])
    }

    @Test func a_service_is_on_off_or_unknown() {
        let rows: [JSON] = [["id": "a", "state": "on"], ["id": "b", "state": "off"], ["id": "c", "last": ["ok": false, "text": "자리가 없어요"]]]
        let all = rows.compactMap(Service.init)
        #expect(all.map(\.isOn) == [true, false, nil] && all.map(\.last?.text) == [nil, nil, "자리가 없어요"] && all[2].last?.isGood == false)
    }

    @Test func this_phone_knows_itself_in_the_list() throws {
        let link = try #require(Phones(["devices": [["id": "a", "via": ["lan"], "me": true, "push": true], ["id": "b", "seen": 1_760_000_000]]]))
        #expect(link.phones.map(\.isMe) == [true, false] && link.phones[0].ways == [.near] && link.phones[1].ways.isEmpty)
        #expect(link.relay == .off)
    }

    @Test func a_bot_is_linked_only_when_a_person_spoke_to_it() {
        #expect(Bot(["state": "waiting", "bot": "plop_bot"])?.state == .waiting)
        #expect(Bot(["linked": true, "on": false])?.state == .linked)
        #expect(Bot(["linked": false, "on": false])?.state == Bot.State.none)
    }

    @Test func the_computer_hides_what_it_cannot_do() throws {
        let machine = try #require(Machine(["version": "3.0.0", "up": 60, "computer": ["os": "windows", "can": ["awake": true, "screen": false, "모름": true]]]))
        #expect(!machine.isMac && machine.skills == [.awake])
        #expect(Awake(["available": false, "on": true]) == nil)
    }

    @Test func erasing_names_exactly_one_thing() {
        let row = { (kind: Trash.Kind, key: String) in Trash.Row(kind: kind, key: key, title: "", note: nil, daysLeft: 1) }
        let sent = [row(.thread, "12"), row(.memo, "3"), row(.project, "여행"), row(.addon, "tidy")].map(API.erase)
        #expect(sent.map(\.path) == ["/trash/purge", "/trash/purge", "/trash/purge", "/addons/tidy/purge"])
        #expect(sent.prefix(3).map { $0.body.flatMap { JSON(reading: $0) } } == [["thread": 12], ["memo": 3], ["project": "여행"]])
        #expect(API.emptyTrash.body.flatMap { JSON(reading: $0) } == ["all": true])
    }
}
