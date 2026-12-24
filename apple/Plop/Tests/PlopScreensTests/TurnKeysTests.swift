#if os(macOS)
import AppKit
import PlopData
import SwiftUI
import Testing
@testable import PlopScreens
@testable import PlopStore

/// 글쇠로 답하기. 잘못 답하면 되돌릴 수 없는 것이 있어서, 받지 않아야 할 때 받지 않는지를 본다.
@Suite(.serialized) struct TurnKeysTests {
    /// 띄우지 않고도 글쇠를 받는 창.
    private final class Stage: NSWindow {
        override var isKeyWindow: Bool { true }
        override var canBecomeKey: Bool { true }
    }

    private func card(_ id: Int) -> JSON {
        func act(_ name: String, _ label: String) -> JSON {
            ["id": .string(name), "label": .string(label), "call": ["path": .string("/ask/\(id)"), "body": ["pick": .string(name)]]]
        }
        return [
            "id": .int(id), "kind": "명령",
            "card": ["kind": "ask", "text": .string("명령 \(id)"), "ref": .string("ask:\(id)"), "acts": [act("allow", "허용"), act("once", "이번만"), act("deny", "거절")]],
        ]
    }

    private func opened(_ asks: [JSON]) async throws -> (Plop, FakeTransport, NSWindow) {
        let fake = FakeTransport(state: ["asks": .array(asks)])
        let plop = Plop(id: "keys", name: "시험", over: fake)
        plop.wake()
        try await wait("카드가 온다") { plop.work.count == asks.count }
        let window = Stage(contentRect: CGRect(x: -30_000, y: -30_000, width: 700, height: 900), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: TurnsView().furnished(by: plop))
        window.contentView?.layoutSubtreeIfNeeded()
        return (plop, fake, window)
    }

    private func wait(_ what: Comment, _ isTrue: () -> Bool) async throws {
        let end = ContinuousClock.now + .seconds(60)
        while !isTrue() {
            try #require(ContinuousClock.now < end, what)
            try await Task.sleep(for: .milliseconds(5))
        }
    }

    private func press(_ code: UInt16, _ text: String, _ window: NSWindow, _ flags: NSEvent.ModifierFlags = []) throws {
        let event = try #require(
            NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: window.windowNumber, context: nil, characters: text,
                charactersIgnoringModifiers: text, isARepeat: false, keyCode: code))
        NSApplication.shared.sendEvent(event)
    }

    private func picks(_ fake: FakeTransport) -> [String] {
        fake.calls(.post).map { "\($0.path) \($0.body.flatMap { JSON(reading: $0) }?["pick"].text ?? "")" }
    }

    @Test func numbers_and_enter_answer_the_first_card_only() async throws {
        let (plop, fake, window) = try await opened([card(1), card(2), card(3)])
        defer { window.contentView = nil }
        // 막 뜬 카드는 읽기 전이다
        try press(36, "\r", window)
        try await Task.sleep(for: .milliseconds(700))
        #expect(plop.work.count == 3 && fake.calls(.post).isEmpty)
        let first = ContinuousClock.now
        // 숫자는 화면에 보이는 왼쪽부터다: 거절, 이번만, 허용
        try press(18, "1", window)
        try await wait("맨 왼쪽 단추") { picks(fake) == ["/ask/1 deny"] }
        // 다음 카드가 올라오자마자 또 누른 것은 받지 않는다. 바쁜 컴퓨터에서 0.6초가 이미 지났으면 받는 것이 맞으므로 견주지 않는다
        try press(36, "\r", window)
        let isEarly = ContinuousClock.now - first < .milliseconds(600)
        try await Task.sleep(for: .milliseconds(700))
        #expect(!isEarly || picks(fake).count == 1)
        if picks(fake).count == 1 { try press(36, "\r", window) }
        try await wait("으뜸 단추") { picks(fake) == ["/ask/1 deny", "/ask/2 allow"] }
        #expect(plop.work.turns.map(\.id) == ["ask:3"])
    }

    @Test func arrows_move_to_the_next_card() async throws {
        let (_, fake, window) = try await opened([card(1), card(2)])
        defer { window.contentView = nil }
        try press(125, "", window)
        try await Task.sleep(for: .milliseconds(50))
        try press(125, "", window)
        try await Task.sleep(for: .milliseconds(700))
        try press(36, "\r", window)
        try await wait("둘째 카드에 답한다") { picks(fake) == ["/ask/2 allow"] }
    }

    @Test func nothing_is_answered_while_writing_or_with_a_modifier() async throws {
        let (plop, fake, window) = try await opened([card(1)])
        defer { window.contentView = nil }
        try await Task.sleep(for: .milliseconds(700))
        try press(36, "\r", window, .command)
        let words = NSTextView(frame: CGRect(x: 0, y: 0, width: 100, height: 20))
        window.contentView?.addSubview(words)
        #expect(window.makeFirstResponder(words))
        try press(18, "1", window)
        try await Task.sleep(for: .milliseconds(80))
        #expect(plop.work.count == 1 && fake.calls(.post).isEmpty)
    }
}
#endif
