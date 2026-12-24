import Foundation
import PlopData

/// 보낸 말 하나가 지금 어디쯤인지.
public struct Sending: Identifiable, Equatable {
    public enum State: Equatable {
        case going
        /// 차례가 오거나 이어지면 보낸다.
        case waiting
        /// 본체가 받아 이 번호로 적었다. 소식에 보이면 사라진다.
        case sent(talk: Int?)
        case failed(String)
    }
    public var line: Line
    public var state: State
    public var id: String { line.id }
}

/// 못 보낸 말과 보내는 중인 말. 앱을 껐다 켜도 남는다.
final class Outbox {
    private(set) var lines: [Sending]
    private let box: Box

    init(_ box: Box) {
        self.box = box
        lines = box.load().map { Sending(line: $0, state: .waiting) }
    }

    private struct Place: Hashable {
        var thread: Int?
        var project: String?
    }

    /// 지금 보낼 것들. 같은 곳에 쓴 말은 앞의 것이 닿은 뒤에 나가서 차례가 뒤바뀌지 않는다.
    func next() -> [Line] {
        var busy = Set<Place>()
        return lines.compactMap { sending in
            let place = Place(thread: sending.line.thread, project: sending.line.project)
            switch sending.state {
            case .going: busy.insert(place)
            case .waiting: if busy.insert(place).inserted { return sending.line }
            case .sent, .failed: break
            }
            return nil
        }
    }

    func add(_ line: Line) {
        lines.append(Sending(line: line, state: .waiting))
        keep()
    }

    func mark(_ id: String, _ state: Sending.State) {
        guard let i = lines.firstIndex(where: { $0.id == id }) else { return }
        lines[i].state = state
        keep()
    }

    /// 하던 일을 바꾸려던 말을 끝난 뒤에 이어 할 말로.
    func ease(_ id: String) {
        guard let i = lines.firstIndex(where: { $0.id == id }) else { return }
        lines[i].line.change = nil
    }

    func drop(_ id: String) {
        lines.removeAll { $0.id == id }
        keep()
    }

    /// 소식에 나타난 말은 이제 본체의 것이다.
    func drop(seen talks: Set<Int>) {
        let before = lines.count
        lines.removeAll { if case .sent(let talk?) = $0.state { talks.contains(talk) } else { false } }
        if lines.count != before { keep() }
    }

    func erase() {
        lines = []
        keep()
    }

    /// 본체가 받은 것은 다시 켜도 보내지 않는다.
    private func keep() {
        box.save(lines.filter { if case .sent = $0.state { false } else { true } }.map(\.line))
    }
}

private extension Line {
    /// 스레드도 프로젝트도 정하지 않고 홈에서 한 말.
    var isHome: Bool { thread == nil && project == nil }
}

extension Plop {
    /// 말을 보낸다. 바로 보이고, 이어져 있지 않으면 적어 두었다가 이어지면 한 번 보낸다.
    public func send(_ line: Line) {
        var line = line
        // 결과에 답한 말은 그 일의 스레드에 이어진다. 번호를 함께 적어야 거기에 바로 보인다
        if line.thread == nil, let job = line.job { line.thread = work.page(job: job).value?.thread }
        if line.isHome { sorting.sent() }
        outbox.add(line)
        sendNext()
    }

    /// 안 된 말을 다시 보낸다. `later` 면 하던 일을 바꾸는 대신 끝난 뒤에 이어 하게 한다.
    public func resend(_ id: String, later: Bool = false) {
        if later { outbox.ease(id) }
        if refused[id] != nil { refused[id] = nil }
        outbox.mark(id, .waiting)
        sendNext()
    }

    /// 스레드를 정하지 않고 보낸 말의 답. 아직 오지 않았으면 nil.
    public func reply(to line: String) -> Talk? {
        guard let id = replies[line] else { return nil }
        return home.rows.lazy.compactMap { if case .talk(let talk) = $0, talk.id == id { talk } else { nil } }.first
    }

    private func follow(_ line: Line, _ sent: Sent) {
        if let thread = sent.thread ?? sent.parts.first?.thread {
            landed[line.id] = thread
        } else if let talk = sent.talk {
            replies[line.id] = sent.reply
            landing[talk] = line.id
            land()
        }
    }

    public func discard(_ id: String) {
        outbox.drop(id)
        draw()
    }

    /// 보낼 수 있는 것을 다 보낸다.
    func sendNext() {
        for line in outbox.next() {
            outbox.mark(line.id, .going)
            Task { await deliver(line) }
        }
        draw()
    }

    private func deliver(_ line: Line) async {
        do throws(Fault) {
            let sent = try await wire.ask(Self.pack(line))
            if let mac = sent.mac { return hand(line, to: mac) }
            remark(line, sent)
            if line.thread == nil { follow(line, sent) }
            if line.isHome { sorting.took(line.id, sent) }
            if let often = sent.often { suggest(often, project: line.project) }
            outbox.mark(line.id, .sent(talk: sent.talk))
            sendNext()
            // 본체에 적힌 말이 보이기 시작할 때까지는 보낸 줄을 그대로 둔다
            if let thread = line.thread {
                await threads.reload(thread)
            } else if let project = line.project {
                await projects.reload(project)
            } else if let talk = sent.talk, !isTold(talk) {
                return
            }
            outbox.drop(line.id)
            draw()
        } catch {
            guard !error.isPassing else { return hold(line) }
            outbox.mark(line.id, .failed(error.line))
            if line.thread == nil { refused[line.id] = error.line }
            if line.isHome { sorting.failed() }
            sendNext()
        }
    }

    /// 폴더를 골랐거나 여러 스레드로 나눠 보냈으면 어디로 갔는지 한마디.
    private func remark(_ line: Line, _ sent: Sent) {
        if line.isHandedOut { spread = sent.parts.compactMap(\.thread) }
        guard line.thread != nil || line.project != nil, line.isNew != true else { return }
        #if os(macOS)
        let folder = line.folder.map { "\($0.name) · " } ?? ""
        if line.isHandedOut { tell(folder + say("\(sent.parts.count)개 스레드에 전송")) } else if !folder.isEmpty { tell(folder + say("전송됨")) }
        #else
        if line.thread == nil, let folder = line.folder { tell(say("작업 폴더 · \(folder.name)")) }
        #endif
    }
    /// 붙인 것을 글자로 바꾸는 일은 화면을 멈추지 않게 뒤에서 한다.
    @concurrent private nonisolated static func pack(_ line: Line) async -> Query<Sent> { API.send(line) }

    /// 다른 컴퓨터가 받았다. 돌려받은 번호는 그쪽 것이라 여기 스레드로 치면 엉뚱한 것이 열린다.
    private func hand(_ line: Line, to mac: String) {
        handed[line.id] = mac
        outbox.drop(line.id)
        sendNext()
        work.afar.refresh()
        tell(say("‘\(mac)’에 맡겼어요"))
    }

    /// 쓰는 중인 답을 멈춘다. 지금까지 쓴 글은 남는다.
    public func stop(talk: Int) { act(API.stop(talk: talk)) }
    /// 그 스레드에서 지금 하는 것 하나를 멈춘다: 견주는 중이면 모두, 답을 쓰는 중이면 그 답, 아니면 하던 일.
    public func stop(thread: Int) {
        let chat = threads.open(thread)
        if !chat.racing.isEmpty {
            cancel(race: chat.racing)
        } else if let talk = chat.answering {
            stop(talk: talk)
        } else if let job = chat.going {
            cancel(job: job)
        }
    }

    /// 말과 답, 거기서 나온 일을 다른 스레드로 옮긴다. `to` 가 nil 이면 새 스레드로. 옮겨 간 스레드를 돌려준다.
    public func move(talk: Int, from: Int, to: Int?) async -> Int? {
        guard let new = await get(API.move(talk: talk, to: to)) else { return nil }
        for id in [from, new] { threads.refresh(id) }
        threads.bench.refresh()
        return new
    }

    /// 지금은 닿지 않는다. 다시 이어지면 바로 보내고, 이어져 있는데도 안 됐으면 조금 뒤에 다시 해 본다.
    /// 표(rid)가 있어서 두 번 닿아도 본체는 한 번만 받는다.
    private func hold(_ line: Line) {
        outbox.mark(line.id, .waiting)
        draw()
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(5))
            if self?.reach == .live { self?.sendNext() }
        }
    }
}
