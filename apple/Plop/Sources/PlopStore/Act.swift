import Foundation
import PlopData

/// 아래에 잠깐 띄우는 한 마디.
public struct Word: Identifiable, Equatable {
    public enum Kind { case plain, fault, undo }
    public let id: Int
    public var text: String
    public var kind: Kind
}

/// 되돌릴 수 있는 동안 기다리는 것 하나. 새것이 오면 앞의 것은 바로 보낸다.
final class Undos {
    struct Deed {
        var word: Int
        var send: () async -> Void
        var back: () -> Void
        var clock: Task<Void, Never>
    }
    var deed: Deed?
}

/// 못 보낸 말과 보내는 중인 말.
final class Outbox {
    private(set) var lines: [Sending]
    private let box: Box

    init(_ box: Box) {
        self.box = box
        lines = box.load().map { Sending(line: $0, state: .waiting) }
    }

    func add(_ line: Line) {
        lines.append(Sending(line: line, state: .going))
        box.save(lines.map(\.line))
    }

    func mark(_ id: String, _ state: Sending.State) {
        guard let i = lines.firstIndex(where: { $0.id == id }) else { return }
        lines[i].state = state
        // 본체가 받은 것은 다시 켜도 보내지 않는다
        box.save(lines.filter { if case .sent = $0.state { false } else { true } }.map(\.line))
    }

    func drop(_ ids: Set<String>) {
        guard !ids.isEmpty else { return }
        lines.removeAll { ids.contains($0.id) }
        box.save(lines.map(\.line))
    }

    func erase() {
        lines = []
        box.save([])
    }
}

/// 보낸 말 하나가 지금 어디쯤인지.
public struct Sending: Identifiable, Equatable {
    public enum State: Equatable {
        case going
        /// 이어지면 보낸다.
        case waiting
        /// 본체가 받아 이 번호로 적었다. 소식에 보이면 사라진다.
        case sent(talk: Int?)
        case failed(String)
    }
    public var line: Line
    public var state: State
    public var id: String { line.id }
}

extension Plop {
    // MARK: 하는 법

    /// 먼저 보이고, 보내고, 안 되면 되돌리며 까닭을 말한다.
    @discardableResult
    func act(_ call: Call, _ edit: @escaping (inout World) -> Void = { _ in }) -> Task<Bool, Never> {
        let id = guess(edit)
        return Task {
            do throws(Fault) {
                try await wire.tell(call)
                unguess(id, keeps: true)
                return true
            } catch {
                unguess(id, keeps: false)
                tell(error.line, .fault)
                return false
            }
        }
    }

    /// 볼 때만 가져오는 것을 바꾼다.
    @discardableResult
    func act<Value>(_ call: Call, on shelf: Shelf<Value>, _ edit: @escaping (inout Value) -> Void) -> Task<Bool, Never> {
        let id = shelf.cover(edit)
        return Task {
            do throws(Fault) {
                try await wire.tell(call)
                shelf.uncover(id, keeps: true)
                return true
            } catch {
                shelf.uncover(id, keeps: false)
                tell(error.line, .fault)
                return false
            }
        }
    }

    /// 묻지 않고 지운다. 7초 동안 되돌릴 수 있고, 그 뒤에야 본체에 보낸다.
    func later(_ text: String, hide: () -> [Int], show: @escaping ([Int], Bool) -> Void, send call: Call) {
        // 되돌리는 단추는 하나뿐이다. 앞의 것은 이제 되돌릴 수 없으니 바로 보낸다
        settleNow()
        let covers = hide()
        let word = tell(text, .undo)
        let send = { [weak self] in
            guard let self else { return }
            do throws(Fault) {
                try await wire.tell(call)
                show(covers, true)
            } catch {
                show(covers, false)
                tell(error.line, .fault)
            }
        }
        let clock = Task { [weak self] in
            try? await Task.sleep(for: Self.undoTime)
            guard !Task.isCancelled else { return }
            self?.settleNow()
        }
        undos.deed = Undos.Deed(word: word, send: send, back: { show(covers, false) }, clock: clock)
    }

    static let undoTime = Duration.seconds(7)

    /// 방금 지운 것을 되돌린다.
    public func undo() {
        guard let deed = undos.deed else { return }
        deed.clock.cancel()
        undos.deed = nil
        deed.back()
        if word?.id == deed.word { word = nil }
    }

    private func settleNow() {
        guard let deed = take() else { return }
        Task { await deed.send() }
    }

    /// 앱이 닫히거나 뒤로 갈 때. 다 보낼 때까지 기다린다.
    func commit() async {
        await take()?.send()
    }

    private func take() -> Undos.Deed? {
        guard let deed = undos.deed else { return nil }
        deed.clock.cancel()
        undos.deed = nil
        if word?.id == deed.word { word = nil }
        return deed
    }

    /// 한 마디 띄운다. 되돌리기는 그 일이 끝날 때까지, 나머지는 읽을 만큼만.
    @discardableResult
    func tell(_ text: String, _ kind: Word.Kind = .plain) -> Int {
        let id = (word?.id ?? 0) + 1
        word = Word(id: id, text: text, kind: kind)
        hush?.cancel()
        guard kind != .undo else { return id }
        hush = Task { [weak self] in
            try? await Task.sleep(for: .seconds(kind == .fault ? 6 : 3))
            guard !Task.isCancelled, let self, word?.id == id else { return }
            word = nil
        }
        return id
    }
}

// MARK: - 말하기

extension Plop {
    /// 말을 보낸다. 이어져 있지 않으면 적어 두었다가 이어지면 한 번 보낸다.
    public func send(_ line: Line) {
        outbox.add(line)
        draw()
        Task { await deliver(line) }
    }

    /// 못 보낸 말을 다시 보낸다.
    public func resend(_ id: String) {
        guard let line = outbox.lines.first(where: { $0.id == id })?.line else { return }
        outbox.mark(id, .going)
        draw()
        Task { await deliver(line) }
    }

    public func discard(_ id: String) {
        outbox.drop([id])
        draw()
    }

    private func deliver(_ line: Line) async {
        do throws(Fault) {
            let sent = try await wire.ask(API.send(line))
            outbox.mark(line.id, .sent(talk: sent.talk))
            // 말로 남지 않는 것(바로 일이 된 것)은 소식에 나타나지 않으니 지금 걷는다
            if sent.talk == nil { outbox.drop([line.id]) }
            if let thread = sent.thread ?? line.thread { threads.refresh(thread) }
        } catch {
            outbox.mark(line.id, error.isPassing ? .waiting : .failed(error.line))
        }
        draw()
    }

    /// 이어졌다. 기다리던 말을 쓴 차례대로 보낸다. 표(rid)가 있어서 두 번 닿아도 한 번만 받는다.
    func sendWaiting() async {
        for sending in outbox.lines where sending.state == .waiting {
            outbox.mark(sending.id, .going)
            draw()
            await deliver(sending.line)
        }
    }
}
