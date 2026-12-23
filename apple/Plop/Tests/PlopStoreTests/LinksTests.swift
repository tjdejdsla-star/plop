import Foundation
import PlopLink
import Testing
@testable import PlopStore

/// 아직 잠금을 풀지 않은 폰의 열쇠고리.
private struct Shut: Vault {
    func all() throws -> [PlopLink.Computer] { throw VaultTrouble.locked }
    func save(_ computer: PlopLink.Computer) throws { throw VaultTrouble.locked }
    func remove(_ id: PlopLink.Computer.ID) throws { throw VaultTrouble.locked }
}

private struct Empty: Vault {
    func all() throws -> [PlopLink.Computer] { [] }
    func save(_ computer: PlopLink.Computer) throws {}
    func remove(_ id: PlopLink.Computer.ID) throws {}
}

private func folder() -> URL { .temporaryDirectory.appending(path: "links-\(UUID().uuidString)") }

@Test func the_list_follows_the_keys() {
    let place = folder()
    defer { try? FileManager.default.removeItem(at: place) }
    let computers = Computers(keeping: place) { _ in FakeTransport() }
    computers.add(.init(id: "a", name: "집"))
    computers.add(.init(id: "b", name: "가게"))
    #expect(computers.chosen == "b")
    // 열쇠가 사라진 것은 빠지고, 목록에 없던 것은 들어온다
    computers.match([.init(id: "a", name: "집"), .init(id: "c", name: "학교")])
    #expect(computers.all.map(\.id) == ["a", "c"])
    #expect(computers.chosen == "a")
    computers.match([])
    #expect(computers.plop == nil)
}

@Test func a_locked_phone_keeps_its_computers() {
    let place = folder()
    defer { try? FileManager.default.removeItem(at: place) }
    let before = Computers(keeping: place) { _ in FakeTransport() }
    before.add(.init(id: "a", name: "집"))
    let phone = Phone(name: "시험 폰", app: "1")
    let shut = Links(keeping: place, as: phone, vault: Shut())
    #expect(shut.isLocked)
    #expect(shut.computers.all.map(\.id) == ["a"])
    // 정말로 열쇠가 없을 때만 목록에서 뺀다
    let open = Links(keeping: place, as: phone, vault: Empty())
    #expect(!open.isLocked)
    #expect(open.computers.all.isEmpty)
}
