import PlopData
import PlopDesign
import PlopStore
import SwiftUI

/// "다음 할 것"을 누르는 손. 카드의 단추와 "…" 이 같은 것을 하게 한 곳에서 풀이한다.
struct NextHand {
    let finish: Finish
    let thread: Int?
    let plop: Plop
    let go: Go
    let open: OpenURLAction
    let ask: Asker

    /// `sent` 는 본체에 보냈을 때만 불린다. 화면을 열기만 했거나 묻는 말에 그만두면 불리지 않는다.
    func callAsFunction(_ next: Next, sent: @escaping () -> Void = {}) {
        guard let question = next.asks else { return press(next, sent) }
        ask(next.label, question, yes: next.label) { press(next, sent) }
    }

    private func press(_ next: Next, _ sent: () -> Void) {
        guard let left = plop.press(next, job: finish.job, thread: thread) else { return sent() }
        switch left {
        case .open(let media): go(show(media).map(Place.show) ?? .result(finish.job))
        case .web(let url): open(url)
        case .share: if let show = show(nil) { Task { await Sender.send(show, plop) } }
        case .write: write()
        case .other: go(.seat(finish.job, again: true))
        case .check: if let thread { go(.thread(thread)) } else { go(.turns) }
        default: break
        }
    }

    private func show(_ media: Media?) -> Show? {
        let all = finish.shown(plop.work.outcome(of: finish.job)) + finish.files.compactMap { Show($0) }
        return media.map { media in all.first { $0.media == media } ?? Show(.file, media) } ?? all.first
    }

    private func write() {
        if let thread {
            plop.pens[.thread(thread)].isTyping = true
        } else {
            plop.pens[.job(finish.job)].isTyping = true
            go(.result(finish.job))
        }
    }
}

private extension Finish {
    /// 카드에 그림을 싣지 않는 본체도 있다. 그때는 끝난 일의 것을 쓴다.
    func shown(_ outcome: Outcome?) -> [Show] { shows.isEmpty ? outcome?.shows ?? [] : shows }
}
