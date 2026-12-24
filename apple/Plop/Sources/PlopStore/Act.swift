import Foundation
import PlopData

/// 먼저 바꿔 보인 것 하나를 끝맺는 손. 본체가 받았으면 true 로 굳히고, 아니면 false 로 되돌린다.
typealias Cover = (_ keeps: Bool) -> Void

/// 아래에 잠깐 띄우는 한 마디.
public struct Word: Identifiable, Equatable {
    public enum Kind { case plain, fault, undo }
    /// 말 옆의 단추 하나. 되돌리기는 `Kind.undo` 가 스스로 갖는다.
    public struct Button {
        public let title: String
        /// 어디로 데려가는 단추. 그러면 알림 줄 어디를 눌러도 간다.
        public var isWay = false
        public let press: () -> Void
    }
    public let id: Int
    public var text: String
    public var kind: Kind
    public var button: Button?

    public static func == (left: Word, right: Word) -> Bool { left.id == right.id }
}

/// 되돌릴 수 있는 동안 기다리는 것 하나.
struct Deed {
    var word: Int
    var call: Call
    /// 여러 개를 한꺼번에 할 때의 나머지.
    var rest: [Call]
    var covers: [Cover]
    var clock: Task<Void, Never>
}

/// 본체가 이미 한 일을 되돌리는 길. 그 말이 떠 있는 동안만 쓴다.
struct Back {
    var word: Int
    var call: Call
    var refresh: () -> Void
}

extension Plop {
    /// 되돌릴 수 있는 시간.
    static let undoTime = Duration.seconds(7)

    /// 먼저 바꿔 보이고(`covers`), 보내고, 안 되면 되돌리며 까닭을 말한다.
    ///
    ///     act(API.rename(thread: id, title), threads.bench.cover { … })
    @discardableResult
    func act(_ call: Call, _ covers: Cover...) -> Task<Bool, Never> { act(call) { echo in covers.forEach { $0(echo != nil) } } }

    /// 본체가 말하지 않으면 `done` 을 띄운다.
    @discardableResult
    func act(_ call: Call, done: String?, _ covers: Cover...) -> Task<Bool, Never> { act(call, saying: done) { echo in covers.forEach { $0(echo != nil) } } }

    /// 보내고 답을 듣는다. 안 됐으면 `heard` 에 nil 이 간다.
    /// 본체의 답에 든 말과 되돌리기는 여기서 알림이 된다. `saying` 과 `undo` 는 본체가 말하지 않았을 때의 것이다.
    /// 스위치처럼 누른 것이 그 자리에 바로 보이면 `isSeen` 으로 본체의 말을 삼킨다. 그때 `saying` 이 있으면 그것만 말한다.
    @discardableResult
    func act(
        _ call: Call, saying: String? = nil, isSeen: Bool = false, undo: Call? = nil, refresh: @escaping () -> Void = {}, _ heard: @escaping (Echo?) -> Void
    ) -> Task<Bool, Never> {
        order.add(call) { [weak self] in
            guard let self else { return false }
            do throws(Fault) {
                let echo = Echo(try await wire.tell(call))
                heard(echo)
                show(isSeen ? saying : echo.line ?? saying, undo: echo.undo ?? undo, refresh)
                return true
            } catch {
                heard(nil)
                tell(error.line, .fault)
                return false
            }
        }
    }

    private func show(_ line: String?, undo call: Call?, _ refresh: @escaping () -> Void) {
        guard let call else {
            if let line { tell(line) }
            return
        }
        back = Back(word: tell(line ?? say("했어요"), .undo, for: Self.undoTime), call: call, refresh: refresh)
    }

    /// Mac 에서만 하는 말. 폰은 누른 줄이 눈앞에서 바뀌어 말하지 않는다.
    nonisolated static func onMac(_ words: String) -> String? {
        #if os(macOS)
        words
        #else
        nil
        #endif
    }

    /// 묻지 않고 지운다. 7초 동안 되돌릴 수 있고, 그 뒤에야 본체에 보낸다.
    func later(_ text: String, _ call: Call, and rest: [Call] = [], _ covers: Cover...) {
        // 되돌리는 단추는 하나뿐이다. 앞의 것은 이제 되돌릴 수 없으니 바로 보낸다
        if let last = takeDeed() { act(last) }
        let word = tell(text, .undo)
        let clock = Task { [weak self] in
            try? await Task.sleep(for: Self.undoTime)
            guard !Task.isCancelled, let self, let deed = takeDeed() else { return }
            act(deed)
        }
        deed = Deed(word: word, call: call, rest: rest, covers: covers, clock: clock)
    }

    /// 방금 한 것을 되돌린다. 아직 보내지 않은 것이면 그만두고, 이미 한 것이면 되돌려 달라고 한다.
    public func undo() {
        guard let back, back.word == word?.id else {
            takeDeed()?.covers.forEach { $0(false) }
            return
        }
        self.back = nil
        word = nil
        act(back.call, refresh: back.refresh) { if $0 != nil { back.refresh() } }
    }

    /// 앱이 닫히거나 뒤로 갈 때. 되돌리기를 기다리던 것까지, 누른 것을 다 보낼 때까지 기다린다.
    func commit() async {
        if let deed = takeDeed() { act(deed) }
        await order.finish()
    }

    /// 마지막 것까지 받아들여야 바꿔 보인 것을 굳힌다. 중간에 다시 물으면 아직 안 된 것이 되살아난다.
    private func act(_ deed: Deed) {
        let all = [deed.call] + deed.rest
        for call in all.dropLast() { act(call) }
        if let last = all.last { act(last) { echo in deed.covers.forEach { $0(echo != nil) } } }
    }

    private func takeDeed() -> Deed? {
        guard let deed else { return nil }
        self.deed = nil
        deed.clock.cancel()
        if word?.id == deed.word { word = nil }
        return deed
    }

    /// 한 마디 띄운다. 되돌리기는 그 일이 끝날 때까지(`time` 이 없으면), 나머지는 읽을 만큼만.
    @discardableResult
    public func tell(_ text: String, _ kind: Word.Kind = .plain, for time: Duration? = nil) -> Int {
        words += 1
        let id = words
        word = Word(id: id, text: text, kind: kind)
        hush?.cancel()
        guard kind != .undo || time != nil else { return id }
        hush = Task { [weak self] in
            try? await Task.sleep(for: time ?? .seconds(kind == .fault ? 6 : 3))
            guard !Task.isCancelled, let self, word?.id == id else { return }
            word = nil
        }
        return id
    }

    /// 한 마디와 그 옆의 단추. 되돌리기만큼 머문다.
    public func tell(_ text: String, _ button: String, isWay: Bool = false, press: @escaping () -> Void) {
        let id = tell(text, for: Self.undoTime)
        if word?.id == id { word?.button = Word.Button(title: button, isWay: isWay, press: press) }
    }

    /// 묻고 답을 받는다. 안 되면 까닭을 말하고 nil.
    func get<Answer: Sendable>(_ query: Query<Answer>) async -> Answer? {
        do throws(Fault) { return try await wire.ask(query) } catch {
            tell(error.line, .fault)
            return nil
        }
    }
}
