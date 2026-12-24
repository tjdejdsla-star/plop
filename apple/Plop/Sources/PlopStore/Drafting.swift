import Observation
import PlopData

/// 시안을 고르는 동안의 것: 보고 있는 시안과 덧붙일 말. 넘겨 보는 화면과 크게 보는 화면이 함께 본다.
@Observable public final class Drafting {
    public var spot: String?
    public var note = ""
    public fileprivate(set) var isSending = false
    /// 고르거나 다시 만들게 한 번수. 늘면 고르던 화면이 닫힌다.
    public fileprivate(set) var done = 0
}

extension Plop {
    /// 시안 하나를 골라 그것으로 이어서 하게 한다. `draft` 가 nil 이면 모두 새로 만든다.
    /// 본체가 받은 다음에야 닫힌 것으로 바꾼다. 받지 않으면 적던 말과 고르던 자리가 그대로 남는다.
    public func choose(draft: String?, of job: Int) {
        let desk = work.drafting(job)
        guard !desk.isSending else { return }
        desk.isSending = true
        let note = desk.note.isEmpty ? nil : desk.note
        let call = draft.map { API.pick(job: job, draft: $0, note: note) } ?? API.moreDrafts(job: job, note: note)
        act(call, saying: draft.map { say("\($0)안으로 이어서 만들어요") } ?? say("시안을 새로 만들어요")) { [weak self] echo in
            desk.isSending = false
            guard echo != nil, let self else { return }
            (desk.note, desk.spot) = ("", nil)
            desk.done += 1
            close(job, draft)
        }
    }

    private func close(_ job: Int, _ draft: String?) {
        let cover = guess { world in
            for i in world.outcomes.indices where world.outcomes[i].job == job {
                world.outcomes[i].drafts?.picked = draft
                world.outcomes[i].drafts?.isOpen = false
                world.outcomes[i].drafts?.isRemade = draft == nil
            }
        }
        cover(true)
    }
}
