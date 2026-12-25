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
    /// 과정을 펼쳐 보여 달라고 한 때. 접힌 줄이 이것을 보고 열리고 그 자리로 간다.
    @State private var story: Date?
    /// 닫힌 결과에 이어서 말하려고 쓰는 칸을 열었나.
    @State private var isWriting = false
    /// 이 화면에서 답장한 수.
    @State private var said = 0

    public init(job: Int) {
        self.job = job
    }

    public var body: some View {
        let outcome = plop.work.outcome(of: job)
        Group {
            if let outcome, let drafts = outcome.drafts, drafts.isOpen, drafts.items.count > 1 {
                DraftsPage(job: job, title: outcome.title, drafts: drafts)
            } else {
                page(outcome)
            }
        }
        // 결과마다 처음 열 때 한 번. 옆에 띄워 둔 채 "안 읽음으로"를 고르면 그대로 남아야 한다
        .task(id: outcome?.id) { if outcome?.isFresh == true { plop.seen(job: job) } }
        // 시안을 골랐으면 할 일이 끝났다
        .onChange(of: outcome?.drafts == nil ? 0 : plop.work.drafting(job).done) { was, now in if now > was { leave?() } }
    }

    private func page(_ outcome: Outcome?) -> some View {
        Leaf(plop.work.page(job: job).value?.job.title ?? say("결과"), .own, kicker: outcome?.project, width: Extent.reading) {
            Loaded(plop.work.page(job: job), lost: isBeside ? say("결과 로드 실패") : nil) { page in
                #if os(macOS)
                if isBeside { ResultPaper(page: page) { link } } else { whole(page, outcome) }
                #else
                whole(page, outcome)
                #endif
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            // 찾지 못한 일에는 이어서 말할 데가 없고, 대화 옆에서 보는 것은 그 대화에 답한다
            .bottomBar { if !isBeside, let page = plop.work.page(job: job).value { foot(page, outcome) } }
        } tail: {
            if !isBeside || Novel.foot.isIn { BarMenu(.dots, say("더 보기")) { menu(outcome) }.bareButtons() }
        }
    }

    @Environment(\.leave) private var leave

    #if os(macOS)
    @Environment(\.leafFoot) private var foot
    /// 대화 옆의 살펴보기 칸에 놓였나.
    private var isBeside: Bool { foot != nil }
    #else
    private var isBeside: Bool { false }
    #endif

    private func whole(_ page: JobPage, _ outcome: Outcome?) -> some View {
        ScrollViewReader { reader in
            Column(width: Extent.reading) {
                BigName(page.job.title, kicker: [outcome?.project, say("결과")].compactMap(\.self).joined(separator: " · "))
                under(page)
                DraftsNote(outcome: outcome).padding(.top, -6).padding(.bottom, Space.large)
                link.padding(.bottom, links ? Space.large : 0)
                ResultBody(page: page, outcome: outcome)
                ResultMore(page: page, outcome: outcome, asked: story).padding(.top, Space.wide)
                if let thread = page.thread {
                    ResultTalk(thread: thread, target: .job(job), said: said, plop: plop) { reader.scrollTo(ResultTalk.end, anchor: .bottom) }.padding(.top, 18)
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .padding(.horizontal, pick(0, 2))
            .animation(Move.small, value: links)
            .onChange(of: story) {
                // 펼쳐진 다음이라야 갈 자리가 있다
                Task { withAnimation(Move.small) { reader.scrollTo(ResultMore.story, anchor: .top) } }
            }
        }
    }

    /// 제목 바로 아래: 따로 고른 모델, 맡길 때의 폴더와 권한, AI 가 바뀌었으면 그 한 줄.
    @ViewBuilder private func under(_ page: JobPage) -> some View {
        let model = [page.finish?.worker, page.job.worker, page.job.pick?.worker].compactMap { $0?.special }.first
        if model != nil || page.job.basis != nil || page.job.handoff != nil {
            VStack(alignment: .leading, spacing: 0) {
                if let model { Text(model).type(.sub).foregroundStyle(Tone.faint).padding(.top, 6) }
                if let basis = page.job.basis { BasisLines(basis).padding(.top, 12) }
                if let handoff = page.job.handoff { HandoffLine(handoff: handoff).padding(.top, 12) }
            }
            .padding(.top, -Space.large - pick(0, 6))
            .padding(.bottom, Space.large + pick(0, 6))
        }
    }

    /// 보통은 늘 쓰는 칸. 더 새 결과가 나왔거나 이어서 하는 중이면 까닭만 적고, 메뉴에서 이어서 말하기를 고르면 칸이 열린다.
    @ViewBuilder private func foot(_ page: JobPage, _ outcome: Outcome?) -> some View {
        if let closed = outcome?.closed, !isWriting, said == 0 {
            HStack(spacing: 8) {
                Glyph(closed.isNewer ? .out : .turning, 11, .semibold).foregroundStyle(Tone.trace)
                Text(closed.text).type(.sub).foregroundStyle(Tone.faint).lineLimit(2)
            }
            .frame(maxWidth: .infinity, minHeight: 52)
            .padding(.bottom, 6)
            .talkWidth()
            .modifier(FootGround(fades: false))
            .accessibilityElement(children: .combine)
        } else {
            VStack(alignment: .leading, spacing: 0) {
                if isWriting || said > 0 { ReplyStrip(title: page.job.title) { if said == 0 { isWriting = false } }.closable(said == 0) }
                WriteBar(.job(job), said > 0 ? say("메시지 입력") : nil) { _ in
                    said += 1
                    // 스레드가 없는 일이면 답은 첫 화면의 대화에 온다
                    if page.thread == nil { plop.remark(say("보냈어요")) }
                }
            }
            .modifier(FootGround(fades: true))
        }
    }

    @ViewBuilder private var link: some View {
        if links { LinkCard(job: job) { links = false } }
    }

    private func menu(_ outcome: Outcome?) -> [[MenuItem]] {
        let rate = outcome?.rate ?? 0
        let page = plop.work.page(job: job).value
        // 다시 맡겨 두고 앞의 결과를 볼 때가 있다. 그때는 평가할 것도, 처음부터 다시 할 것도 없다
        let phase = page?.job.phase ?? .done
        var first: [MenuItem] = []
        if outcome?.closed != nil, !isWriting, said == 0 {
            first.append(MenuItem(say("이어서 말하기"), .reply) {
                isWriting = true
                plop.pens[.job(job)].isTyping = true
            })
        }
        if let show = (outcome?.shows.first ?? page?.shows.first) {
            // 글은 이 화면에 이미 펼쳐져 있다
            if show.kind != .doc { first.append(MenuItem(say("크게 보기"), .widen) { go(.show(show)) }) }
            first.append(MenuItem(say("파일로 내보내기"), .share) { Task { await Sender.send(show, plop) } })
        }
        first.append(MenuItem(say("과정 보기"), .steps) { story = .now })
        if outcome?.closed == nil { first.append(MenuItem(say("모델 바꿔 다시 하기"), .filter) { go(.seat(job, again: true)) }) }
        if let thread = page?.thread { first.append(MenuItem(say("이 결과로 이야기하기"), .talk) { go(.thread(thread)) }) }
        let judge = [
            MenuItem(say("좋아요"), chosen: rate > 0) { plop.rate(job: job, rate > 0 ? 0 : 1) },
            MenuItem(say("아쉬워요"), chosen: rate < 0) { plop.rate(job: job, rate < 0 ? 0 : -1) },
        ]
        var rest = [
            MenuItem(say("바뀐 것 보기"), .text) { go(.changes(job)) }, MenuItem(say("작업 과정 보기"), .steps) { go(.job(job)) },
            MenuItem(say("링크로 보내기"), .link) { links = true },
        ]
        if phase.isOver { rest.append(MenuItem(say("처음부터 다시 하기"), .retry) { plop.retry(job: job) }) }
        return [first, phase == .done ? judge : [], rest]
    }
}

private extension Worker {
    /// 이름만으로 모델을 알 수 없는 Codex 는 무엇이 했는지 적는다.
    var special: String? {
        guard ai == .codex, let name = label ?? model, !["", "auto", "default", "codex"].contains(name.lowercased()) else { return nil }
        return "\(ai.name) · \(name)"
    }
}

/// 아이폰에서 아래 막대의 뒤. 스레드와 달리 막대 뒤는 바탕만 있고, 글은 막대에 닿기 앞에서 짧게 사라진다.
private struct FootGround: ViewModifier {
    let fades: Bool
    @Environment(\.ground) private var ground

    func body(content: Content) -> some View {
        #if os(iOS)
        content.background(ground).background(alignment: .top) {
            if fades {
                LinearGradient(colors: [ground.opacity(0), ground], startPoint: .top, endPoint: .bottom)
                    .frame(height: 28).offset(y: -28).allowsHitTesting(false)
            }
        }
        #else
        content
        #endif
    }
}

/// 카드의 내용, 결과가 글이면 그 글 전부.
private struct ResultBody: View {
    let page: JobPage
    let outcome: Outcome?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.large) {
            if let finish = page.finish {
                ResultCard(page: finish)
            } else {
                Text(outcome?.line ?? say("요약 없음")).type(.body).foregroundStyle(outcome?.line == nil ? Tone.faint : Tone.strong)
                if !page.shows.isEmpty { ShowStrip(shows: page.shows) }
            }
            if let doc {
                DocInline(show: doc, told: page.finish?.head ?? outcome?.line, name: page.job.title).padding(.top, 4)
            }
        }
    }

    /// 볼 것에 글이 없으면 맨 앞의 파일이 글인지 본다.
    private var doc: Show? {
        if let doc = (page.finish?.shows ?? page.shows).first(where: { $0.kind == .doc }) { return doc }
        guard let file = page.finish?.files.first, ["md", "markdown", "txt"].contains(file.name.split(separator: ".").last?.lowercased() ?? "") else { return nil }
        return Show(file)
    }
}

/// 결과를 더 알고 싶을 때만 보는 것들. 두 줄로 접혀 있다.
private struct ResultMore: View {
    static let story = "story"
    let page: JobPage
    let outcome: Outcome?
    let asked: Date?
    @State private var opensMore = false
    @State private var opensStory = Taste.opensSteps
    @Environment(\.go) private var go

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let more = outcome?.report?.more, !more.isEmpty { Fold(say("더 알아둘 것 \(more.count)가지"), $opensMore) { lines(more) } }
            Fold(say("과정 보기"), $opensStory) { VStack(alignment: .leading, spacing: 18) { story } }.id(Self.story)
            if page.finish == nil, let used = page.job.used {
                HStack(spacing: 6) {
                    Text(say("이 일이 쓴 양")).type(.tag, .semibold).foregroundStyle(Tone.faint)
                    Text(used).type(.sub).monospacedDigit().foregroundStyle(Tone.trace).lineLimit(2)
                }
                .padding(.top, 18)
                .accessibilityElement(children: .combine)
            }
        }
        .onChange(of: asked) { withAnimation(Move.small) { opensStory = true } }
    }

    /// 누가 언제, 무엇을 바꿨고, 어떻게 확인했고, 무슨 말을 남겼는지.
    @ViewBuilder private var story: some View {
        let report = outcome?.report
        Button { go(.job(page.job.id)) } label: {
            HStack(spacing: 8) {
                Text(say("작업 기록 열기")).type(.value, .medium).foregroundStyle(Tone.strong)
                Glyph(.next, 11, .semibold).foregroundStyle(Tone.trace)
            }
            .frame(minHeight: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(DimStyle())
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
        if let shows = outcome?.shows.filter(\.isPicture), !shows.isEmpty, page.finish?.shows.isEmpty ?? false { ShowStrip(shows: shows) }
        if let process = page.finish?.process { ProcessFace(process: process, job: page.job.id) }
        if let pairs = report?.changes, !pairs.isEmpty, page.finish?.process?.changes.isEmpty ?? true { part(say("바뀐 것 \(pairs.count)가지")) { PairList(pairs: pairs) } }
        if let verdict = report?.verdict, let words = verdict.text { part(verdict.label) { Text(words).type(.plain).foregroundStyle(Tone.muted) } }
        if let line = report?.review?.line { Text(line).type(.plain).foregroundStyle(Tone.muted) }
        if let proof = report?.evidence, !proof.isEmpty { part(say("확인한 것 \(max(proof.count, report?.evidenceCount ?? 0))가지")) { checked(proof) } }
        if let said = page.result { part(say("AI 가 남긴 말")) { Snippet(Writing(said)).textLook(.said) } }
        if let asked = page.asked { part(say("내가 맡긴 말")) { Text(asked).type(.plain).foregroundStyle(Tone.muted).textSelection(.enabled) } }
        if !page.spent.isEmpty {
            part(say("쓴 양")) {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(page.spent, id: \.self) { Text($0).type(.sub).monospacedDigit().foregroundStyle(Tone.faint).fixedSize(horizontal: false, vertical: true) }
                }
            }
        }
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
    /// 바깥에서 펴기도 하는 줄이면 그 값. 아니면 스스로 기억한다.
    private let given: Binding<Bool>?
    @State private var own = false

    init(_ title: String, _ open: Binding<Bool>? = nil, @ViewBuilder inside: () -> Inside) {
        self.title = title
        given = open
        self.inside = inside()
    }

    var body: some View {
        let isOpen = given ?? $own, open = isOpen.wrappedValue
        VStack(alignment: .leading, spacing: 0) {
            Hairline()
            Button { withAnimation(Move.small) { isOpen.wrappedValue.toggle() } } label: {
                HStack {
                    Text(title).type(.value, .medium).foregroundStyle(Tone.muted)
                    Spacer(minLength: Space.small)
                    Glyph(.down, 12, .semibold).foregroundStyle(Tone.trace).rotationEffect(.degrees(open ? 180 : 0))
                }
                .frame(minHeight: pick(42, 50))
                .contentShape(Rectangle())
            }
            .buttonStyle(DimStyle())
            .feel(open)
            if open { inside.frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 14).transition(.opacity) }
        }
    }
}
