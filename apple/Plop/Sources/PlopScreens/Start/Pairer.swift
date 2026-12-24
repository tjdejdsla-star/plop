import Foundation
import PlopLink
import PlopStore

/// 폰을 컴퓨터에 잇는 차례. 화면은 `step` 만 보고 그린다. QR 은 어디서 왔든(카메라, 사진, 붙여 넣기, 링크) 여기로 모인다.
@Observable public final class Pairer {
    public enum Step: Hashable {
        case find, scan
        /// 어느 컴퓨터인지 보이고 묻는다. 남이 보낸 링크로 엉뚱한 컴퓨터에 이어지지 않게, 밖에서 온 표는 반드시 묻는다.
        case ask(Ticket)
        case join(Ticket)
        /// 표가 아직 쓸 만하면 함께 들고 있다가 그대로 다시 해 본다.
        case fail(String, Ticket?)
    }

    public private(set) var step = Step.find
    /// 방금 이은 컴퓨터. 보이고 나면 화면이 지운다.
    public var joined: String?
    /// 내 Apple 계정의 컴퓨터 가운데 아직 잇지 않은 것. 나만 보는 자리에 있던 것이라 묻지 않고 이어도 된다.
    public private(set) var mine: [Ticket] = []
    public let links: Links
    @ObservationIgnored private let family: (any Kindred)?
    @ObservationIgnored private var work: Task<Void, Never>?
    /// 사람이 그만두었거나 컴퓨터가 받지 않은 것. 이번에는 다시 저절로 잇지 않는다.
    @ObservationIgnored private var isShy = false
    @ObservationIgnored private var refused: Set<Ticket> = []

    public init(_ links: Links, family: (any Kindred)? = nil) { (self.links, self.family) = (links, family) }

    // MARK: 내 계정의 컴퓨터

    /// 화면이 보이는 동안 내 계정의 컴퓨터를 찾는다. 이어 둔 것이 없고 찾은 것이 하나뿐이면 묻지 않고 잇는다.
    /// 다른 기기에서 막 놓은 것은 조금 뒤에 오므로 이어서 살핀다.
    public func seek() async {
        guard family != nil else { return }
        repeat {
            look()
            if step == .find, mine.count == 1, links.computers.all.isEmpty, !links.hasLeft, !isShy { join(mine: mine[0]) }
            try? await Task.sleep(for: .seconds(2))
        } while !Task.isCancelled
    }

    private func look() {
        let new = family?.tickets().filter { !links.knows($0) && !refused.contains($0) } ?? []
        if new != mine { mine = new }
    }

    /// 내 컴퓨터에 잇는다. 컴퓨터가 꺼져 있거나 인터넷이 없으면 사람이 그만둘 때까지 다시 해 본다.
    public func join(mine ticket: Ticket) {
        work?.cancel()
        step = .join(ticket)
        work = Task {
            while !Task.isCancelled {
                do { return finish(try await pair(ticket)) } catch {
                    guard !Task.isCancelled, step == .join(ticket) else { return }
                    guard error is Trouble, Self.canRetry(error) else {
                        // 컴퓨터가 거둔 묵은 말이다. 없던 것으로 하고 QR 로 잇게 둔다
                        refused.insert(ticket)
                        look()
                        return step = error as? Trouble == .expired ? .find : .fail(Self.say(error), nil)
                    }
                }
                try? await Task.sleep(for: .seconds(3))
            }
        }
    }

    private func pair(_ ticket: Ticket) async throws -> String {
        try await links.pair(ticket)
        return links.computers.plop?.name ?? ticket.name
    }

    private func finish(_ name: String) { (joined, step) = (name, .find) }

    // MARK: QR

    public func read(_ text: String) {
        do throws(Ticket.Wrong) { take(try Ticket(text)) } catch { step = .fail(error.say, nil) }
    }

    public func take(_ ticket: Ticket) {
        work?.cancel()
        step = .ask(ticket)
    }

    public func fail(_ why: String) { step = .fail(why, nil) }
    public func scan() { step = .scan }

    /// 처음으로 돌아간다. 잇던 중이면 그만둔다.
    public func rest() {
        work?.cancel()
        if case .join = step { isShy = true }
        step = .find
    }

    public func join() {
        let ticket: Ticket
        switch step {
        case .ask(let new): ticket = new
        case .fail(_, let old?): ticket = old
        default: return
        }
        step = .join(ticket)
        work = Task {
            do {
                finish(try await pair(ticket))
            } catch {
                guard !Task.isCancelled, step == .join(ticket) else { return }
                step = .fail(Self.say(error), Self.canRetry(error) ? ticket : nil)
            }
        }
    }

    nonisolated static func say(_ error: any Error) -> String {
        switch error {
        case let trouble as Trouble: trouble.say
        case VaultTrouble.locked: PlopScreens.say("폰의 잠금을 푼 뒤에 다시 해 주세요.")
        case is VaultTrouble: PlopScreens.say("이 폰의 열쇠고리에 적지 못했어요. 폰을 다시 켠 뒤에 해 주세요.")
        default: PlopScreens.say("컴퓨터에 닿지 않아요. 잠시 뒤에 다시 해 주세요.")
        }
    }

    /// 컴퓨터가 그 표를 받아 보지 못했을 때만 같은 표로 다시 할 수 있다.
    private nonisolated static func canRetry(_ error: any Error) -> Bool {
        switch error as? Trouble {
        case .computerOff, .phoneOffline, .relayDown, .clock: true
        case .none: true
        default: false
        }
    }
}
