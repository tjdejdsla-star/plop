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
        Leaf(plop.work.page(job: job).value?.job.title ?? say("결과"), .own, kicker: outcome?.project, width: Extent.reading) {
            Loaded(plop.work.page(job: job)) { page in
                #if os(macOS)
                if isBeside, let said = page.result { ResultPaper(title: page.job.title, said: said) { link } } else { whole(page, outcome) }
                #else
                whole(page, outcome)
                #endif
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            // 찾지 못한 일에는 이어서 말할 데가 없고, 대화 옆에서 보는 것은 그 대화에 답한다
            .bottomBar { if !isBeside, plop.work.page(job: job).value != nil { WriteBar(.job(job)) } }
        } tail: {
            BarMenu(.dots, say("더 보기")) { menu(outcome) }.popup($other) { RetryMenu(job: job) }.bareButtons()
        }
        .task(id: outcome?.isFresh) { if outcome?.isFresh == true { plop.seen(job: job) } }
    }

    #if os(macOS)
    @Environment(\.leafFoot) private var foot
    /// 대화 옆의 살펴보기 칸에 놓였나.
    private var isBeside: Bool { foot != nil }
    #else
    private var isBeside: Bool { false }
    #endif

    private func whole(_ page: JobPage, _ outcome: Outcome?) -> some View {
        Column(width: Extent.reading) {
            BigName(page.job.title, kicker: [outcome?.project, say("결과")].compactMap(\.self).joined(separator: " · "))
            link.padding(.bottom, links ? Space.large : 0)
            ResultBody(page: page, outcome: outcome)
            ResultMore(page: page, outcome: outcome).padding(.top, Space.wide)
        }
        .padding(.horizontal, pick(0, 2))
        .animation(Move.small, value: links)
    }

    @ViewBuilder private var link: some View {
        if links { LinkCard(job: job) { links = false } }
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
            phase == .done && Novel.menus.isIn ? judge : [],
            (Novel.menus.isIn ? [MenuItem(say("링크로 보내기"), .link) { links = true }] : [])
                + (outcome?.shows.first ?? page?.shows.first).map { show in [MenuItem(say("다른 앱으로 보내기"), .share) { Task { await Sender.send(show, plop) } }] }.orEmpty,
            [MenuItem(say("AI 바꿔 다시 하기"), .spark) { other = true }]
                + (phase.isOver && Novel.menus.isIn ? [MenuItem(say("처음부터 다시 하기"), .retry) { plop.retry(job: job) }] : []),
            (page?.thread).map { thread in [MenuItem(say("스레드 보기"), .talk) { go(.thread(thread)) }] }.orEmpty
                + [MenuItem(say("바뀐 것 보기"), .text) { go(.changes(job)) }, MenuItem(say("작업 과정 보기"), .steps) { go(.job(job)) }],
        ]
    }
}

private extension Optional where Wrapped == [MenuItem] {
    var orEmpty: [MenuItem] { self ?? [] }
}

#if os(macOS)
/// 살펴보기 칸에서 그림도 파일도 없는 결과. 옆 대화의 카드를 되풀이하지 않고 AI 가 남긴 글을 그대로 읽는다.
private struct ResultPaper<Top: View>: View {
    let title: String
    let said: String
    @ViewBuilder let top: Top
    @State private var isWide = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                top
                Text(title).type(20, .bold).foregroundStyle(Tone.strong).accessibilityAddTraits(.isHeader)
                Snippet(Writing(said))
            }
            .textSelection(.enabled)
            .frame(maxWidth: 730, alignment: .leading)
            .padding(isWide ? 44 : 28)
            .frame(maxWidth: .infinity)
        }
        .onGeometryChange(for: Bool.self) { $0.size.width > 480 } action: { isWide = $0 }
        .livelyScroll()
    }
}
#endif

/// 카드의 내용, 시안, 결과가 글이면 그 글 전부.
private struct ResultBody: View {
    let page: JobPage
    let outcome: Outcome?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.large) {
            if let finish = page.finish {
                ResultCard(page: finish)
            } else {
                Text(outcome?.line ?? page.job.title).type(.body).foregroundStyle(Tone.strong)
                if !page.shows.isEmpty { ShowStrip(shows: page.shows) }
            }
            if let drafts = outcome?.drafts { DraftPicker(drafts: drafts, job: page.job.id) }
            if let doc = (page.finish?.shows ?? page.shows).first(where: { $0.kind == .doc }) { DocInline(show: doc) }
        }
    }
}

/// 결과를 더 알고 싶을 때만 보는 것들. 두 줄로 접혀 있다.
private struct ResultMore: View {
    let page: JobPage
    let outcome: Outcome?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let more = outcome?.report?.more, !more.isEmpty { Fold(say("더 알아둘 것 \(more.count)가지")) { lines(more) } }
            Fold(say("과정 보기"), isOpen: Taste.opensSteps) { VStack(alignment: .leading, spacing: 18) { story } }
        }
    }

    /// 누가 언제, 무엇을 바꿨고, 어떻게 확인했고, 무슨 말을 남겼는지.
    @ViewBuilder private var story: some View {
        let report = outcome?.report
        HStack(spacing: 6) {
            if let worker = page.finish?.worker ?? page.job.worker {
                EngineDot(worker.ai.dot, side: 7)
                Text(worker.line)
            }
            if let at = page.finish?.at ?? outcome?.at { Text(at.formatted(.dateTime.month().day().hour().minute())) }
        }
        .type(.sub)
        .foregroundStyle(Tone.faint)
        // 카드에 싣지 않은 미리보기
        if let shows = outcome?.shows.filter(\.isPicture), !shows.isEmpty, page.finish?.shows.isEmpty ?? false, outcome?.drafts == nil { ShowStrip(shows: shows) }
        if let process = page.finish?.process { ProcessFace(process: process) }
        if let pairs = report?.changes, !pairs.isEmpty, page.finish?.process?.changes.isEmpty ?? true { part(say("바뀐 것 \(pairs.count)가지")) { PairList(pairs: pairs) } }
        if let verdict = report?.verdict, let words = verdict.text { part(verdict.label) { Text(words).type(.plain).foregroundStyle(Tone.muted) } }
        if let line = report?.review?.line { Text(line).type(.plain).foregroundStyle(Tone.muted) }
        if let proof = report?.evidence, !proof.isEmpty { part(say("확인한 것 \(max(proof.count, report?.evidenceCount ?? 0))가지")) { checked(proof) } }
        if let said = page.result { part(say("AI 가 남긴 말")) { Snippet(Writing(said)) } }
        if let asked = page.asked { part(say("내가 맡긴 말")) { Text(asked).type(.plain).foregroundStyle(Tone.muted).textSelection(.enabled) } }
    }

    private func part<Inside: View>(_ head: String, @ViewBuilder inside: () -> Inside) -> some View {
        VStack(alignment: .leading, spacing: Space.small) {
            Text(head).type(.sub, .semibold).foregroundStyle(Tone.faint)
            inside()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func lines(_ all: [String]) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(all.indices, id: \.self) { i in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Circle().fill(Tone.muted).frame(width: 4, height: 4).offset(y: -3)
                    Text(all[i]).type(.plain).foregroundStyle(Tone.muted)
                }
            }
        }
    }

    private func checked(_ all: [String]) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(all.indices, id: \.self) { i in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Glyph(.check, 11, .semibold).foregroundStyle(Tone.muted).frame(width: 14)
                    Text(all[i]).type(.plain).foregroundStyle(Tone.muted)
                }
            }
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
    @State private var open: Bool

    init(_ title: String, isOpen: Bool = false, @ViewBuilder inside: () -> Inside) {
        self.title = title
        _open = State(initialValue: isOpen)
        self.inside = inside()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Hairline()
            Button { withAnimation(Move.small) { open.toggle() } } label: {
                HStack {
                    Text(title).type(.value, .medium).foregroundStyle(Tone.muted)
                    Spacer(minLength: Space.small)
                    Glyph(.down, 12, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(open ? 180 : 0))
                }
                .frame(minHeight: pick(42, 50))
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            if open { inside.frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 14).transition(.opacity) }
        }
    }
}
