import Foundation
import PlopLink
import PlopStore

/// 폰을 컴퓨터에 잇는 차례. 화면은 `step` 만 보고 그린다. QR 은 어디서 왔든(카메라, 사진, 붙여 넣기, 링크) 여기로 모인다.
@Observable public final class Pairer {
    public enum Step: Hashable {
        case find, scan
        /// 어느 컴퓨터인지 보이고 묻는다. 남이 보낸 링크로 엉뚱한 컴퓨터에 이어지지 않게, 묻지 않고 잇는 길은 없다.
        case ask(Ticket)
        case join(Ticket)
        /// 표가 아직 쓸 만하면 함께 들고 있다가 그대로 다시 해 본다.
        case fail(String, Ticket?)
    }

    public private(set) var step = Step.find
    /// 방금 이은 컴퓨터. 보이고 나면 화면이 지운다.
    public var joined: String?
    public let links: Links
    @ObservationIgnored private var work: Task<Void, Never>?

    public init(_ links: Links) { self.links = links }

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
                try await links.pair(ticket)
                joined = links.computers.plop?.name ?? ticket.name
                step = .find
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
