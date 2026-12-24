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
    /// 어느 AI 로 다시 할지 고르는 메뉴.
    @Binding var other: Bool

    /// 본체에 보낸 것이면 참, 화면만 열었으면 거짓.
    func callAsFunction(_ next: Next) -> Bool {
        guard let left = plop.press(next, job: finish.job, thread: thread) else { return true }
        switch left {
        case .open(let media): go(show(media).map(Place.show) ?? .result(finish.job))
        case .web(let url): open(url)
        case .share: if let show = show(nil) { Task { await Sender.send(show, plop) } }
        case .write: write()
        case .other: other = true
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

extension Next.Act {
    var icon: Icon? {
        switch self {
        case .again, .afresh: .retry
        case .follow, .reply, .write: .reply
        case .check: .check
        case .open: .widen
        case .web: .open
        case .share: .share
        case .other: .spark
        case .cancel: .stop
        case .call: .move
        }
    }
}

/// 어느 AI 로 다시 할지.
struct RetryMenu: View {
    let job: Int
    @Environment(Plop.self) private var plop

    var body: some View {
        MenuList((plop.settings.engines.value?.all ?? []).filter(\.canWork).map(items))
            .task { await plop.settings.engines.watch() }
    }

    private func items(_ engine: PlopData.Engine) -> [MenuItem] {
        if engine.models.isEmpty { return [MenuItem(engine.name) { pick(.init(engine: engine.id)) }] }
        return engine.models.map { model in MenuItem(model.name, sub: model.title) { pick(.init(engine: engine.id, model: model.id)) } }
    }

    private func pick(_ seat: Engines.Seat) {
        plop.assign(job: job, to: seat, again: true)
        plop.remark(say("다른 AI 로 처음부터 다시 해요"))
    }
}

private extension Finish {
    /// 카드에 그림을 싣지 않는 본체도 있다. 그때는 끝난 일의 것을 쓴다.
    func shown(_ outcome: Outcome?) -> [Show] { shows.isEmpty ? outcome?.shows ?? [] : shows }
}
