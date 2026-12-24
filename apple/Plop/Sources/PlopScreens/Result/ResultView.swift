import PlopData
import PlopDesign
import PlopStore
import PlopText
import SwiftUI

/// 결과 한 장: 글, 파일, 다음 단추, 그리고 카드에는 다 담지 못한 것.
public struct ResultView: View {
    private let job: Int
    @Environment(Plop.self) private var plop
    @Environment(\.go) private var go
    @State private var links = false
    @State private var other = false

    public init(job: Int) {
        self.job = job
    }

    public var body: some View {
        let outcome = plop.work.outcome(of: job)
        Leaf(say("결과"), .own, kicker: outcome?.project, width: Extent.reading) {
            Loaded(plop.work.page(job: job)) { page in
                Column(width: Extent.reading, gap: Space.wide) {
                    ResultTop(page: page, at: outcome?.at)
                    if links { LinkCard(job: job) { links = false } }
                    ResultBody(page: page, outcome: outcome)
                    ResultMore(page: page, outcome: outcome)
                }
                .animation(Move.small, value: links)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            // 찾지 못한 일에는 이어서 말할 데가 없다
            .bottomBar { if plop.work.page(job: job).value != nil { WriteBar(.job(job), say("이 결과에 이어서 말하기")) } }
        } tail: {
            BarMenu(.dots, say("더 보기")) { menu(outcome) }.popup($other) { RetryMenu(job: job) }
        }
        .task(id: outcome?.isFresh) { if outcome?.isFresh == true { plop.seen(job: job) } }
    }

    private func menu(_ outcome: Outcome?) -> [[MenuItem]] {
        let rate = outcome?.rate ?? 0
        let page = plop.work.page(job: job).value
        // 다시 맡겨 두고 앞의 결과를 볼 때가 있다. 그때는 평가할 것도, 처음부터 다시 할 것도 없다
        let phase = page?.job.phase ?? .done
        let judge = [
            MenuItem(say("좋아요"), chosen: rate > 0) { plop.rate(job: job, rate > 0 ? 0 : 1) },
            MenuItem(say("아쉬워요"), chosen: rate < 0) { plop.rate(job: job, rate < 0 ? 0 : -1) },
        ]
        return [
            phase == .done ? judge : [],
            [MenuItem(say("링크로 보내기"), .link) { links = true }]
                + (outcome?.shows.first ?? page?.shows.first).map { show in [MenuItem(say("다른 앱으로 보내기"), .share) { Task { await Sender.send(show, plop) } }] }.orEmpty,
            [MenuItem(say("AI 바꿔 다시 하기"), .spark) { other = true }]
                + (phase.isOver ? [MenuItem(say("처음부터 다시 하기"), .retry) { plop.retry(job: job) }] : []),
            (page?.thread).map { thread in [MenuItem(say("스레드 보기"), .talk) { go(.thread(thread)) }] }.orEmpty
                + [MenuItem(say("바뀐 것 보기"), .text) { go(.changes(job)) }, MenuItem(say("작업 과정 보기"), .steps) { go(.job(job)) }],
        ]
    }
}

private extension Optional where Wrapped == [MenuItem] {
    var orEmpty: [MenuItem] { self ?? [] }
}

/// 이름과 맡은 AI, 끝난 때.
private struct ResultTop: View {
    let page: JobPage
    let at: Date?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(page.job.title).type(.title).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
            HStack(spacing: 6) {
                if let worker = page.finish?.worker ?? page.job.worker {
                    EngineDot(worker.ai.dot, side: 7)
                    Text(worker.line)
                }
                if let at = page.finish?.at ?? at { Text(at.formatted(.dateTime.month().day().hour().minute())) }
            }
            .type(.sub)
            .foregroundStyle(Tone.faint)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, Space.small)
    }
}

/// 카드의 내용, 시안, 결과가 글이면 그 글 전부.
private struct ResultBody: View {
    let page: JobPage
    let outcome: Outcome?

    var body: some View {
        if let finish = page.finish {
            ResultFace(finish: finish, thread: nil, isPage: true)
        } else {
            VStack(alignment: .leading, spacing: Space.medium) {
                Text(outcome?.line ?? page.job.title).type(.body).foregroundStyle(Tone.strong)
                if !page.shows.isEmpty { ShowStrip(shows: page.shows, bleed: Space.side) }
                if let drafts = outcome?.drafts { DraftPicker(drafts: drafts, job: page.job.id) }
                if let doc = page.shows.first(where: { $0.kind == .doc }) { DocInline(show: doc) }
            }
        }
    }
}

/// 결과를 더 알고 싶을 때만 보는 것들. 접혀 있다.
private struct ResultMore: View {
    let page: JobPage
    let outcome: Outcome?

    var body: some View {
        let report = outcome?.report
        VStack(alignment: .leading, spacing: 0) {
            if let verdict = report?.verdict { note(verdict.label, verdict.text) }
            if let review = report?.review { note(review.line, nil) }
            if let pairs = report?.changes, !pairs.isEmpty, page.finish?.process?.changes.isEmpty ?? true {
                Fold(say("바뀐 것 \(pairs.count)가지")) { PairList(pairs: pairs) }
            }
            if let more = report?.more, !more.isEmpty { Fold(say("더 알아둘 것 \(more.count)가지")) { lines(more) } }
            if let proof = report?.evidence, !proof.isEmpty { Fold(say("확인한 것 \(max(proof.count, report?.evidenceCount ?? 0))가지")) { lines(proof) } }
            if let said = page.result { Fold(say("AI 가 남긴 말")) { Snippet(Writing(said)) } }
            if let asked = page.asked { Fold(say("내가 맡긴 말")) { Text(asked).type(.sub).foregroundStyle(Tone.text).textSelection(.enabled) } }
        }
    }

    private func note(_ head: String, _ text: String?) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(head).type(.sub, .semibold).foregroundStyle(Tone.text)
            if let text { Text(text).type(.sub).foregroundStyle(Tone.muted) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.bottom, Space.medium)
    }

    private func lines(_ all: [String]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(all.indices, id: \.self) { Text(all[$0]).type(.sub).foregroundStyle(Tone.text) }
        }
    }
}

private extension Review {
    var line: String {
        if !isGood { return say("다른 AI 가 다시 보고 걸리는 데가 있다고 했어요") }
        return isFixed ? say("다른 AI 가 다시 보고 고쳤어요") : say("다른 AI 가 다시 보고 괜찮다고 했어요")
    }
}

/// 눌러 펼치는 한 줄.
struct Fold<Inside: View>: View {
    private let title: String
    private let inside: Inside
    @State private var open = false

    init(_ title: String, @ViewBuilder inside: () -> Inside) {
        self.title = title
        self.inside = inside()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Hairline()
            Button { withAnimation(Move.small) { open.toggle() } } label: {
                HStack {
                    Text(title).type(.row).foregroundStyle(Tone.text)
                    Spacer(minLength: Space.small)
                    Glyph(.down, 11, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(open ? 180 : 0))
                }
                .frame(minHeight: Extent.row)
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            if open { inside.frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, Space.large).transition(.opacity) }
        }
    }
}
