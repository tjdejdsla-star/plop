import Foundation
import PlopData
import Testing
@testable import PlopStore

/// 진짜 본체의 자료 폴더. 빈 폴더로 따로 띄운 본체가 있을 때만 아래 시험이 돈다.
///
///     TEST_RUNNER_PLOP_CORE=<자료 폴더> tools/build.sh test PlopStoreTests/CoreTests
private nonisolated let core = ProcessInfo.processInfo.environment["PLOP_CORE"].map { URL(filePath: $0) }

@Suite(.enabled(if: core != nil), .serialized) struct CoreTests {
    private func open() async throws -> Plop {
        let plop = Plop(id: Computer.hereID, name: "시험", over: LocalTransport(folder: try #require(core)))
        plop.wake()
        try await until("진짜 본체에 이어진다") { plop.reach == .live }
        return plop
    }

    /// 선반 하나를 가져와 읽히는지 본다. 비어 있어도 되지만 읽지 못하면 안 된다.
    private func look<T>(_ name: String, _ shelf: Shelf<T>) async {
        await shelf.reload()
        #expect(shelf.value != nil && shelf.fault == nil, "\(name): \(shelf.fault?.line ?? "못 읽음")")
    }

    @Test func every_shelf_can_be_read() async throws {
        let plop = try await open()
        await look("작업실", plop.threads.bench)
        await look("보관함", plop.threads.archived)
        await look("지운 것", plop.threads.trash)
        await look("내 차례", plop.work.inbox)
        await look("메모", plop.memos.page)
        await look("먼저 꺼낸 생각", plop.memos.tips)
        await look("프로젝트", plop.projects.cards)
        await look("더한 기능", plop.auto.addons)
        await look("신호", plop.auto.signals)
        await look("달력", plop.auto.days(from: "2026-12-01", to: "2026-12-31"))
        await look("AI", plop.settings.engines)
        await look("권한", plop.settings.permission)
        await look("허용한 것", plop.settings.grants)
        await look("허용 기록", plop.settings.log())
        await look("새 판", plop.settings.update)
        await look("기억", plop.settings.sheets)
        await look("터미널", plop.files.terminals)
        #expect(plop.word == nil)
        await plop.rest()
    }

    @Test func what_i_do_comes_back_as_news() async throws {
        let plop = try await open()
        let name = "여행 \(UUID().uuidString.prefix(6))"
        plop.add(project: name, about: "가고 싶은 곳")
        await plop.projects.cards.reload()
        plop.pin(project: name, true)
        try await until("고정한 것이 본체에도 남는다") { plop.projects.cards.value?.contains { $0.name == name && $0.isPinned } == true }

        let memo = try #require(await plop.add(memo: "전등은 따뜻한 색으로"))
        await plop.memos.page.reload()
        #expect(plop.memos.page.value?.items.contains { $0.id == memo.id } == true)
        plop.press(memo: memo.id, .delete)
        #expect(plop.memos.page.value?.items.contains { $0.id == memo.id } == false)
        await plop.commit()
        await plop.threads.trash.reload()
        #expect(plop.threads.trash.value?.rows.contains { $0.kind == .memo && $0.key == String(memo.id) } == true)

        plop.set(depth: .easy)
        plop.hold(true)
        try await until("멈춘 것이 소식으로 온다") { plop.work.isPaused && plop.settings.depth == .easy }
        plop.hold(false)
        #expect(plop.word?.kind != .fault, "\(plop.word?.text ?? "")")
        await plop.rest()
    }

    @Test func what_plop_does_by_itself_can_be_made_and_undone() async throws {
        let plop = try await open()
        let made = try #require(await plop.add(booking: .init("물 마시라고 알려 줘", when: "매주 월요일 아침 9시")))
        #expect(made.rule == .weekly([0]) && made.isOn && made.nextAt != nil && made.next != nil, "\(made)")
        try await until("목록에 보인다") { plop.auto.bookings.contains { $0.id == made.id } }
        #expect(await plop.auto.why(made.id) != nil)
        #expect(await plop.auto.ideas().isEmpty == false)
        await look("지난 차례", plop.auto.runs(made.id))
        plop.press(booking: made.id, .pause)
        #expect(plop.auto.bookings.first { $0.id == made.id }?.isOn == false)
        plop.press(booking: made.id, .cancel)
        #expect(!plop.auto.bookings.contains { $0.id == made.id })
        await plop.commit()

        let watching = Task { await plop.auto.signals.watch() }
        defer { watching.cancel() }
        plop.watch(url: "http://127.0.0.1:9/", name: "가게")
        try await until("지켜보는 것에 보인다") { plop.auto.signals.value?.watched.contains { $0.name == "가게" && $0.isMine } == true }
        let id = try #require(plop.auto.signals.value?.watched.first { $0.name == "가게" }?.id)
        plop.set(watched: id, asks: false)
        #expect(plop.auto.signals.value?.watched.first { $0.id == id }?.move == .tell)
        plop.unwatch(id)
        await plop.commit()
        try await until("더는 지켜보지 않는다") { plop.auto.signals.value?.watched.contains { $0.id == id } == false }
        #expect(plop.word?.kind != .fault, "\(plop.word?.text ?? "")")
        await plop.rest()
    }

    @Test func what_i_say_is_kept_once() async throws {
        let plop = try await open()
        let line = Line("전등을 골라 줘", mode: .ask)
        plop.send(line)
        #expect(plop.home.rows.count >= 1)
        try await until("내 말이 본체에 적힌다") {
            plop.outbox.lines.isEmpty && plop.home.rows.contains { if case .talk(let t) = $0 { t.kind == .me && t.text == "전등을 골라 줘" } else { false } }
        }
        // 같은 표로 다시 보내도 하나뿐이다
        let before = plop.home.rows.count
        plop.send(line)
        try await until("다시 보낸 것도 받는다") { plop.outbox.lines.allSatisfy { if case .sent = $0.state { true } else { false } } }
        try await Task.sleep(for: .milliseconds(500))
        #expect(plop.home.rows.count == before)
        await plop.rest()
    }

    @Test func a_file_i_attach_comes_back_whole_and_in_pieces() async throws {
        let plop = try await open()
        let body = Data((0..<300_000).map { UInt8(truncatingIfNeeded: $0 &* 7) })
        let memo = try #require(await plop.add(memo: "표를 붙여요", files: [.init(name: "표.pdf", type: "application/pdf", data: body)]))
        let file = try #require(memo.files.first)
        let media = try #require(file.media)
        #expect(file.name == "표.pdf" && file.kind == .pdf)
        #expect(try await plop.media.data(media) == body)
        let part = try await plop.media.transport.send(API.media(media, bytes: 1000..<1100))
        #expect(part.status == 206 && part.body == body[1000..<1100])
        await plop.rest()
    }

    @Test func a_terminal_can_be_opened_and_typed_in() async throws {
        let plop = try await open()
        let terminal = try await plop.files.openTerminal(in: nil, columns: 80, rows: 24)
        plop.files.type("echo plop-$((40 + 2))\n", in: terminal.id)
        var said = ""
        for await output in plop.files.output(of: terminal.id) {
            said += output.data
            if said.contains("plop-42") { break }
        }
        #expect(said.contains("plop-42"))
        plop.files.close(terminal.id)
        try await Task.sleep(for: .milliseconds(200))
        await plop.rest()
    }
}
