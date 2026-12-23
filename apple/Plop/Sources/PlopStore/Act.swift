import Foundation
import PlopData

/// 먼저 바꿔 보인 것 하나를 끝맺는 손. 본체가 받았으면 true 로 굳히고, 아니면 false 로 되돌린다.
typealias Cover = (_ keeps: Bool) -> Void

/// 아래에 잠깐 띄우는 한 마디.
public struct Word: Identifiable, Equatable {
    public enum Kind { case plain, fault, undo }
    public let id: Int
    public var text: String
    public var kind: Kind
}

/// 되돌릴 수 있는 동안 기다리는 것 하나.
struct Deed {
    var word: Int
    var call: Call
    var covers: [Cover]
    var clock: Task<Void, Never>
}

extension Plop {
    /// 되돌릴 수 있는 시간.
    static let undoTime = Duration.seconds(7)

    /// 먼저 바꿔 보이고(`covers`), 보내고, 안 되면 되돌리며 까닭을 말한다.
    ///
    ///     act(API.rename(thread: id, title), threads.bench.cover { … })
    @discardableResult
    func act(_ call: Call, _ covers: Cover...) -> Task<Bool, Never> {
        order.add(call) { [weak self] in await self?.settle(call, covers) ?? false }
    }

    /// 묻지 않고 지운다. 7초 동안 되돌릴 수 있고, 그 뒤에야 본체에 보낸다.
    func later(_ text: String, _ call: Call, _ covers: Cover...) {
        // 되돌리는 단추는 하나뿐이다. 앞의 것은 이제 되돌릴 수 없으니 바로 보낸다
        if let last = takeDeed() { act(last) }
        let word = tell(text, .undo)
        let clock = Task { [weak self] in
            try? await Task.sleep(for: Self.undoTime)
            guard !Task.isCancelled, let self, let deed = takeDeed() else { return }
            act(deed)
        }
        deed = Deed(word: word, call: call, covers: covers, clock: clock)
    }

    /// 방금 지운 것을 되돌린다.
    public func undo() { takeDeed()?.covers.forEach { $0(false) } }

    /// 앱이 닫히거나 뒤로 갈 때. 되돌리기를 기다리던 것까지, 누른 것을 다 보낼 때까지 기다린다.
    func commit() async {
        if let deed = takeDeed() { act(deed) }
        await order.finish()
    }

    private func act(_ deed: Deed) { _ = order.add(deed.call) { [weak self] in await self?.settle(deed.call, deed.covers) ?? false } }

    private func takeDeed() -> Deed? {
        guard let deed else { return nil }
        self.deed = nil
        deed.clock.cancel()
        if word?.id == deed.word { word = nil }
        return deed
    }

    private func settle(_ call: Call, _ covers: [Cover]) async -> Bool {
        do throws(Fault) {
            try await wire.tell(call)
            covers.forEach { $0(true) }
            return true
        } catch {
            covers.forEach { $0(false) }
            tell(error.line, .fault)
            return false
        }
    }

    /// 한 마디 띄운다. 되돌리기는 그 일이 끝날 때까지, 나머지는 읽을 만큼만.
    @discardableResult
    func tell(_ text: String, _ kind: Word.Kind = .plain) -> Int {
        words += 1
        let id = words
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

    /// 묻고 답을 받는다. 안 되면 까닭을 말하고 nil.
    func get<Answer: Sendable>(_ query: Query<Answer>) async -> Answer? {
        do throws(Fault) { return try await wire.ask(query) } catch {
            tell(error.line, .fault)
            return nil
        }
    }
}
