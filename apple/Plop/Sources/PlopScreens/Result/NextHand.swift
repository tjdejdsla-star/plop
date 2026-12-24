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

    /// 본체에 보낸 것이면 참, 화면만 열었으면 거짓.
    func callAsFunction(_ next: Next) -> Bool {
        guard let left = plop.press(next, job: finish.job, thread: thread) else { return true }
        switch left {
        case .open(let media): go(show(media).map(Place.show) ?? .result(finish.job))
        case .web(let url): open(url)
        case .share: if let show = show(nil) { Task { await Sender.send(show, plop) } }
        case .write: write()
        case .other: go(.seat(finish.job, again: true))
        case .check: if let thread { go(.thread(thread)) } else { go(.turns) }
        default: break
        }
        return false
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
